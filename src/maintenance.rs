use std::net::IpAddr;
use std::time::Duration;

use laravel::cache::{self, Repository};
use laravel::model::{create, update};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::MaintenanceConfig;
use crate::events::{MaintenanceModeDisabled, MaintenanceModeEnabled};
use crate::models::{MaintenanceIp, MaintenanceSetting, MaintenanceToken};

const SETTING_KEY: &str = "maintenance:setting";
const IPS_KEY: &str = "maintenance:ips";
const TOKENS_KEY: &str = "maintenance:tokens";

/// How to turn maintenance mode on, for [`enable`].
#[derive(Debug, Clone)]
pub struct DownOptions {
    /// The message on the 503 page.
    pub message: Option<String>,
    /// The `Retry-After` header of the 503 response, in seconds.
    pub retry_after: i32,
    /// The `Refresh` header of the 503 response, in seconds, if any.
    pub refresh: Option<i32>,
    /// When maintenance mode turns itself off, if it does.
    pub ends_at: Option<Timestamp>,
}

impl Default for DownOptions {
    fn default() -> Self {
        Self {
            message: None,
            retry_after: 60,
            refresh: None,
            ends_at: None,
        }
    }
}

/// Maintenance mode while it's on: what the 503 response says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Downtime {
    /// The message on the 503 page.
    pub message: Option<String>,
    /// The `Retry-After` header, in seconds.
    pub retry_after: i32,
    /// The `Refresh` header, in seconds, if any.
    pub refresh: Option<i32>,
    /// When maintenance mode turns itself off, if it does.
    pub ends_at: Option<Timestamp>,
}

/// Everything the package stores, for `maintenance:status` and dashboards.
#[derive(Debug, Clone)]
pub struct Status {
    /// The settings row, or `None` before maintenance mode was first turned on.
    pub setting: Option<MaintenanceSetting>,
    /// The IP addresses on the whitelist that haven't expired.
    pub ips: Vec<MaintenanceIp>,
    /// The bypass tokens that haven't expired.
    pub tokens: Vec<MaintenanceToken>,
}

/// Whether the application is in maintenance mode. Once the end time passes, this turns
/// maintenance mode off and returns `false`.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn is_down() -> laravel::Result<bool> {
    Ok(downtime().await?.is_some())
}

/// The current maintenance, or `None` when the application is up. Once the end time passes, this
/// turns maintenance mode off and returns `None`.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn downtime() -> laravel::Result<Option<Downtime>> {
    let Some(downtime) = cached(SETTING_KEY, stored_downtime).await? else {
        return Ok(None);
    };

    if downtime.ends_at.is_some_and(|ends_at| !ends_at.is_future()) {
        disable().await?;
        return Ok(None);
    }

    Ok(Some(downtime))
}

/// Turn maintenance mode on, and dispatch [`MaintenanceModeEnabled`].
///
/// # Errors
///
/// Fails when the database, the cache store, or a listener fails.
pub async fn enable(options: DownOptions) -> laravel::Result<()> {
    MaintenanceSetting::update_or_create(
        MaintenanceSetting::id.eq(MaintenanceSetting::ID),
        create!(MaintenanceSetting {
            is_active: true,
            message: options.message.clone(),
            retry_after: options.retry_after,
            refresh_after: options.refresh,
            ends_at: options.ends_at,
            ..
        }),
    )
    .await?;
    flush_cache().await?;

    MaintenanceModeEnabled {
        message: options.message,
        ends_at: options.ends_at,
    }
    .dispatch()
    .await
}

/// Turn maintenance mode off, and dispatch [`MaintenanceModeDisabled`].
///
/// # Errors
///
/// Fails when the database, the cache store, or a listener fails.
pub async fn disable() -> laravel::Result<()> {
    MaintenanceSetting::update_or_create(
        MaintenanceSetting::id.eq(MaintenanceSetting::ID),
        create!(MaintenanceSetting {
            is_active: false,
            ends_at: None::<Timestamp>,
            ..
        }),
    )
    .await?;
    flush_cache().await?;

    MaintenanceModeDisabled.dispatch().await
}

/// Add an IP address to the whitelist, or update its label and expiry.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn add_ip(ip: IpAddr, label: Option<String>, expires_at: Option<Timestamp>) -> laravel::Result<()> {
    MaintenanceIp::update_or_create(
        MaintenanceIp::ip.eq(ip.to_string()),
        create!(MaintenanceIp { label, expires_at, .. }),
    )
    .await?;
    flush_cache().await
}

/// Remove an IP address from the whitelist. Returns whether it was there.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn remove_ip(ip: IpAddr) -> laravel::Result<bool> {
    let deleted = MaintenanceIp::query()
        .filter(MaintenanceIp::ip.eq(ip.to_string()))
        .delete()
        .await?;
    if deleted == 0 {
        return Ok(false);
    }

    flush_cache().await?;
    Ok(true)
}

/// Whether an IP address is on the whitelist and hasn't expired.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn is_ip_allowed(ip: IpAddr) -> laravel::Result<bool> {
    let ips: Vec<(String, Option<Timestamp>)> = cached(IPS_KEY, || async {
        let ips = MaintenanceIp::query().filter(MaintenanceIp::is_active()).get().await?;
        Ok(ips.into_iter().map(|row| (row.ip, row.expires_at)).collect())
    })
    .await?;

    let ip = ip.to_string();
    Ok(ips
        .iter()
        .any(|(allowed, expires_at)| *allowed == ip && is_unexpired(*expires_at)))
}

/// Add a named bypass token, or replace the value and expiry of the token with that name. Only
/// the token's SHA-256 hash is stored, so show the value to whoever needs it now: it can't be
/// read back later.
///
/// # Errors
///
/// Fails when the database or the cache store fails, or when another name already has this
/// token.
pub async fn add_token(name: &str, token: &str, expires_at: Option<Timestamp>) -> laravel::Result<()> {
    MaintenanceToken::update_or_create(
        MaintenanceToken::name.eq(name),
        create!(MaintenanceToken {
            token_hash: hash_token(token),
            expires_at,
            ..
        }),
    )
    .await?;
    flush_cache().await
}

/// Revoke the bypass token with this name. Returns whether it existed.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn revoke_token(name: &str) -> laravel::Result<bool> {
    let deleted = MaintenanceToken::query()
        .filter(MaintenanceToken::name.eq(name))
        .delete()
        .await?;
    if deleted == 0 {
        return Ok(false);
    }

    flush_cache().await?;
    Ok(true)
}

/// The token with this value, if it exists and hasn't expired. Reads the database without the
/// cache.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn find_token(token: &str) -> laravel::Result<Option<MaintenanceToken>> {
    MaintenanceToken::query()
        .filter(MaintenanceToken::token_hash.eq(hash_token(token)) & MaintenanceToken::is_active())
        .first()
        .await
}

/// Whether a token exists and hasn't expired.
///
/// # Errors
///
/// Fails when the database or the cache store fails.
pub async fn is_token_allowed(token: &str) -> laravel::Result<bool> {
    Ok(token_name(&hash_token(token)).await?.is_some())
}

/// The SHA-256 hash of a token, in hex, as the `token_hash` column stores it.
#[must_use]
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Everything the package stores, read from the database without the cache.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn status() -> laravel::Result<Status> {
    Ok(Status {
        setting: MaintenanceSetting::find(MaintenanceSetting::ID).await?,
        ips: MaintenanceIp::query()
            .filter(MaintenanceIp::is_active())
            .order_by(MaintenanceIp::ip)
            .get()
            .await?,
        tokens: MaintenanceToken::query()
            .filter(MaintenanceToken::is_active())
            .order_by(MaintenanceToken::name)
            .get()
            .await?,
    })
}

/// Forget the cached state and IP whitelist. The functions of this crate that change them call
/// this already; call it after changing the tables some other way.
///
/// # Errors
///
/// Fails when the cache store fails.
pub async fn flush_cache() -> laravel::Result<()> {
    if !config().cache {
        return Ok(());
    }

    let store = store()?;
    store.forget(SETTING_KEY).await?;
    store.forget(IPS_KEY).await?;
    store.forget(TOKENS_KEY).await?;
    Ok(())
}

/// The name of the token with this hash, if it exists and hasn't expired.
pub(crate) async fn token_name(hash: &str) -> laravel::Result<Option<String>> {
    let tokens: Vec<(String, String, Option<Timestamp>)> = cached(TOKENS_KEY, || async {
        let tokens = MaintenanceToken::query()
            .filter(MaintenanceToken::is_active())
            .get()
            .await?;
        Ok(tokens
            .into_iter()
            .map(|row| (row.token_hash, row.name, row.expires_at))
            .collect())
    })
    .await?;

    Ok(tokens
        .into_iter()
        .find(|(allowed, _, expires_at)| allowed == hash && is_unexpired(*expires_at))
        .map(|(_, name, _)| name))
}

/// Record that the token with this hash let a request through. With the cache on, this writes
/// at most once a minute per token, so a busy client doesn't write on every request.
pub(crate) async fn mark_used(hash: &str) -> laravel::Result<()> {
    if config().cache
        && !store()?
            .add(&format!("maintenance:used:{hash}"), true, 1.minute())
            .await?
    {
        return Ok(());
    }

    let tokens = MaintenanceToken::query().filter(MaintenanceToken::token_hash.eq(hash));
    update!(tokens {
        last_used_at: laravel::now()
    })
    .await?;
    Ok(())
}

fn is_unexpired(expires_at: Option<Timestamp>) -> bool {
    expires_at.is_none_or(|expires_at| expires_at.is_future())
}

async fn stored_downtime() -> laravel::Result<Option<Downtime>> {
    let setting = MaintenanceSetting::find(MaintenanceSetting::ID).await?;

    Ok(setting.filter(|setting| setting.is_active).map(|setting| Downtime {
        message: setting.message,
        retry_after: setting.retry_after,
        refresh: setting.refresh_after,
        ends_at: setting.ends_at,
    }))
}

/// `load`'s value, kept in the cache unless the cache is turned off.
async fn cached<T, F, Fut>(key: &str, load: F) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    let config = config();
    if !config.cache {
        return load().await;
    }

    let ttl: Duration = config.cache_ttl.into();
    store()?.remember(key, ttl, load).await
}

fn store() -> laravel::Result<Repository> {
    match &config().cache_store {
        Some(name) => cache::store(name),
        None => cache::manager().default_store(),
    }
}

fn config() -> MaintenanceConfig {
    laravel::config().section::<MaintenanceConfig>().clone()
}
