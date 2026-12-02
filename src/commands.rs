use std::net::IpAddr;

use laravel::console::clap::{self, ValueEnum};
use laravel::console::{Console, command};
use laravel::time::{Timestamp, civil};

use crate::maintenance::{self, DownOptions};

/// Put the application into maintenance mode.
#[command("maintenance:down")]
pub async fn down(
    /// The message on the 503 page.
    #[arg(long)]
    message: Option<String>,
    /// The `Retry-After` header, in seconds.
    #[arg(long, default_value_t = 60)]
    retry: i32,
    /// The `Refresh` header, in seconds.
    #[arg(long)]
    refresh: Option<i32>,
    /// An IP address to whitelist. Repeat it for several.
    #[arg(long)]
    allow: Vec<IpAddr>,
    /// A bypass token to add.
    #[arg(long)]
    secret: Option<String>,
    /// The name of the bypass token.
    #[arg(long, default_value = "bypass")]
    token_name: String,
    /// When maintenance mode ends by itself, such as `2026-12-24 03:00:00` (UTC) or
    /// `2026-12-24T03:00:00+02:00`.
    #[arg(long, value_parser = parse_time)]
    ends_at: Option<Timestamp>,
    console: &mut Console,
) -> laravel::Result<()> {
    maintenance::enable(DownOptions {
        message,
        retry_after: retry,
        refresh,
        ends_at,
    })
    .await?;

    for ip in allow {
        maintenance::add_ip(ip, None, None).await?;
        console.info(format!("IP {ip} whitelisted."));
    }

    if let Some(secret) = secret {
        maintenance::add_token(&token_name, &secret, None).await?;
        console.info(format!("Bypass token `{token_name}` set."));
    }

    console.success("Application is now in maintenance mode.");
    Ok(())
}

/// Bring the application out of maintenance mode.
#[command("maintenance:up")]
pub async fn up(console: &mut Console) -> laravel::Result<()> {
    maintenance::disable().await?;
    console.success("Application is now live.");
    Ok(())
}

/// Show the maintenance mode status, the IP whitelist, and the bypass tokens.
#[command("maintenance:status")]
pub async fn status(console: &mut Console) -> laravel::Result<()> {
    let status = maintenance::status().await?;
    let down = maintenance::is_down().await?;
    let setting = status.setting;

    console.table(
        ["Setting", "Value"],
        [
            ["Active".to_owned(), if down { "yes" } else { "no" }.to_owned()],
            [
                "Message".to_owned(),
                or_dash(setting.as_ref().and_then(|setting| setting.message.clone())),
            ],
            [
                "Retry-After".to_owned(),
                setting
                    .as_ref()
                    .map_or_else(|| "-".to_owned(), |setting| format!("{}s", setting.retry_after)),
            ],
            [
                "Refresh".to_owned(),
                or_dash(
                    setting
                        .as_ref()
                        .and_then(|setting| setting.refresh_after.map(|s| format!("{s}s"))),
                ),
            ],
            [
                "Ends at".to_owned(),
                or_dash(setting.as_ref().and_then(|setting| setting.ends_at.map(format_time))),
            ],
        ],
    );

    if !status.ips.is_empty() {
        console.new_line();
        console.line("Whitelisted IPs:");
        ip_table(console, &status.ips);
    }

    if !status.tokens.is_empty() {
        console.new_line();
        console.line("Bypass tokens:");
        token_table(console, &status.tokens);
    }

    Ok(())
}

/// What `maintenance:ip` does.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum IpAction {
    /// Whitelist an IP address.
    Add,
    /// Remove an IP address from the whitelist.
    Remove,
    /// List the whitelisted IP addresses.
    List,
}

/// Manage the IP addresses that pass through maintenance mode.
#[command("maintenance:ip")]
pub async fn ip(
    /// What to do.
    #[arg(value_enum)]
    action: IpAction,
    /// The IP address, for `add` and `remove`.
    address: Option<IpAddr>,
    /// A label for the IP address, for `add`.
    #[arg(long)]
    label: Option<String>,
    /// When the IP address leaves the whitelist, for `add`.
    #[arg(long, value_parser = parse_time)]
    expires_at: Option<Timestamp>,
    console: &mut Console,
) -> laravel::Result<u8> {
    if let IpAction::List = action {
        let ips = maintenance::status().await?.ips;
        if ips.is_empty() {
            console.info("No whitelisted IPs.");
        } else {
            ip_table(console, &ips);
        }
        return Ok(0);
    }

    let Some(ip) = address else {
        console.error("Please provide an IP address.");
        return Ok(1);
    };

    if let IpAction::Add = action {
        maintenance::add_ip(ip, label, expires_at).await?;
        console.success(format!("IP {ip} added to the whitelist."));
    } else if maintenance::remove_ip(ip).await? {
        console.success(format!("IP {ip} removed from the whitelist."));
    } else {
        console.warn(format!("IP {ip} was not on the whitelist."));
    }

    Ok(0)
}

/// What `maintenance:token` does.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum TokenAction {
    /// Add a bypass token, or replace the one with the same name.
    Add,
    /// Revoke a bypass token.
    Revoke,
    /// List the bypass tokens.
    List,
}

/// Manage the bypass tokens.
#[command("maintenance:token")]
pub async fn token(
    /// What to do.
    #[arg(value_enum)]
    action: TokenAction,
    /// The token's name, for `add` and `revoke`.
    name: Option<String>,
    /// The token's value, for `add`. A random UUID when left out.
    value: Option<String>,
    /// When the token expires, for `add`.
    #[arg(long, value_parser = parse_time)]
    expires_at: Option<Timestamp>,
    console: &mut Console,
) -> laravel::Result<u8> {
    if let TokenAction::List = action {
        let tokens = maintenance::status().await?.tokens;
        if tokens.is_empty() {
            console.info("No active tokens.");
        } else {
            token_table(console, &tokens);
        }
        return Ok(0);
    }

    let Some(name) = name else {
        console.error("Please provide a token name.");
        return Ok(1);
    };

    if let TokenAction::Add = action {
        let token = value.unwrap_or_else(|| laravel::str::uuid().to_string());
        maintenance::add_token(&name, &token, expires_at).await?;
        console.success(format!("Token `{name}` added."));
        console.line(format!("Token value: {token}"));
        console.warn("Only its hash is stored: copy the value now, it can't be shown again.");
    } else if maintenance::revoke_token(&name).await? {
        console.success(format!("Token `{name}` revoked."));
    } else {
        console.warn(format!("Token `{name}` was not found."));
    }

    Ok(0)
}

fn ip_table(console: &mut Console, ips: &[crate::models::MaintenanceIp]) {
    console.table(
        ["IP", "Label", "Expires at"],
        ips.iter().map(|ip| {
            [
                ip.ip.clone(),
                or_dash(ip.label.clone()),
                or_dash(ip.expires_at.map(format_time)),
            ]
        }),
    );
}

fn token_table(console: &mut Console, tokens: &[crate::models::MaintenanceToken]) {
    console.table(
        ["Name", "Expires at", "Last used"],
        tokens.iter().map(|token| {
            [
                token.name.clone(),
                or_dash(token.expires_at.map(format_time)),
                or_dash(token.last_used_at.map(format_time)),
            ]
        }),
    );
}

fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "-".to_owned())
}

fn format_time(time: Timestamp) -> String {
    time.strftime("%Y-%m-%d %H:%M:%S UTC").to_string()
}

/// A time from the command line: RFC 3339 with an offset, or a date and time in UTC.
fn parse_time(value: &str) -> Result<Timestamp, String> {
    if let Ok(timestamp) = value.parse::<Timestamp>() {
        return Ok(timestamp);
    }

    value
        .parse::<civil::DateTime>()
        .and_then(|time| time.in_tz("UTC"))
        .map(|time| time.timestamp())
        .map_err(|_| format!("`{value}` isn't a time such as `2026-12-24 03:00:00`"))
}
