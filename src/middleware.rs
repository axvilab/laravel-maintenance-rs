use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use laravel::config::Section;
use laravel::cookie::Cookie;
use laravel::crypt;
use laravel::http::{Method, Next, Request, Response, middleware};
use laravel::lang;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::MaintenanceConfig;
use crate::events::{BypassKind, MaintenanceBypassGranted};
use crate::maintenance::{self, Downtime};

/// What the bypass cookie holds, encrypted with the application's key: the token's hash, never
/// the token itself.
#[derive(Serialize, Deserialize)]
struct BypassCookie {
    purpose: String,
    token_hash: String,
}

const COOKIE_PURPOSE: &str = "laravel-maintenance-bypass";

/// Answers `503 Service Unavailable` while the application is in maintenance mode, unless the
/// request may pass: its path is in `except`, its IP is on the whitelist, or it carries a valid
/// token in the bypass cookie or header. While the application is down, it also serves the
/// bypass URL, `GET /{bypass_prefix}/{token}`, which sets the bypass cookie and redirects home.
///
/// The service provider adds it to the global middleware, so it runs before routing and
/// before the `web` group starts the session: the 503 page doesn't need one. The `web` group's
/// `EncryptCookies` never sees the bypass cookie, so the middleware encrypts it itself.
///
/// It fails open: when it can't read the maintenance state, such as before the package's
/// migrations ran or while the database is down, it lets requests through and logs a warning,
/// rather than failing every request of the site. Once it knows the application is down, a check
/// that fails, such as the IP whitelist, counts as no bypass, so the request gets the 503 page.
#[middleware]
pub async fn check_maintenance_mode(
    config: Section<MaintenanceConfig>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let downtime = match maintenance::downtime().await {
        Ok(Some(downtime)) => downtime,
        Ok(None) => return Ok(next.run(request).await),
        Err(error) => {
            warn_throttled("Can't read the maintenance state, so the request passes", &error);
            return Ok(next.run(request).await);
        }
    };

    if let Some(token) = bypass_url_token(&config, &request) {
        return bypass(&config, &request, &downtime, &token).await;
    }

    if config.except.iter().any(|pattern| request.resembles(pattern)) {
        return Ok(next.run(request).await);
    }

    let ip = request.ip();
    if or_no_bypass(maintenance::is_ip_allowed(ip).await) {
        granted(BypassKind::Ip, ip.to_string()).await;
        return Ok(next.run(request).await);
    }

    if let Some(hash) = request
        .cookie(&config.cookie_name)
        .and_then(|value| cookie_token_hash(&value))
        && let Some(name) = allowed_token(&hash).await
    {
        granted(BypassKind::Cookie, name).await;
        return Ok(next.run(request).await);
    }

    if let Some(token) = request.header(config.header_name.as_str())
        && let Some(name) = allowed_token(&maintenance::hash_token(token)).await
    {
        granted(BypassKind::Header, name).await;
        return Ok(next.run(request).await);
    }

    unavailable(&config, &request, &downtime)
}

/// The token of a `GET /{bypass_prefix}/{token}` request.
fn bypass_url_token(config: &MaintenanceConfig, request: &Request) -> Option<String> {
    if !config.bypass_route || request.method() != Method::GET {
        return None;
    }

    let prefix = config.bypass_prefix.trim_matches('/');
    let token = request
        .path()
        .trim_matches('/')
        .strip_prefix(prefix)?
        .strip_prefix('/')?;

    (!token.is_empty() && !token.contains('/')).then(|| token.to_owned())
}

/// Set the bypass cookie for a valid token and redirect home. An unknown token is a 404, and a
/// token that can't be checked gets the 503 page.
async fn bypass(
    config: &MaintenanceConfig,
    request: &Request,
    downtime: &Downtime,
    token: &str,
) -> laravel::Result<Response> {
    let token_hash = maintenance::hash_token(token);
    let name = match maintenance::token_name(&token_hash).await {
        Ok(Some(name)) => name,
        Ok(None) => laravel::abort!(404),
        Err(error) => {
            warn_throttled("Can't check a maintenance bypass token", &error);
            return unavailable(config, request, downtime);
        }
    };
    mark_used(&token_hash).await;

    granted(BypassKind::Url, name).await;

    let value = crypt::encrypt(BypassCookie {
        purpose: COOKIE_PURPOSE.to_owned(),
        token_hash,
    })?;
    let cookie = Cookie::new(config.cookie_name.clone(), value)
        .path("/")
        .max_age(*config.cookie_lifetime)
        .http_only(true)
        .same_site(config.cookie_same_site);

    Ok(Redirect::to("/").with_cookie(cookie).into_response())
}

/// The token hash in a bypass cookie, or `None` when the cookie isn't one this package set.
fn cookie_token_hash(value: &str) -> Option<String> {
    let cookie: BypassCookie = crypt::decrypt(value).ok()?;
    (cookie.purpose == COOKIE_PURPOSE).then_some(cookie.token_hash)
}

/// The name of the token with this hash, if it exists and hasn't expired. A valid token is
/// marked as used. A token that can't be checked counts as invalid.
async fn allowed_token(hash: &str) -> Option<String> {
    let name = or_no_bypass(maintenance::token_name(hash).await)?;
    mark_used(hash).await;
    Some(name)
}

/// Record that a token was used. Failing to record it doesn't stop the request.
async fn mark_used(hash: &str) {
    if let Err(error) = maintenance::mark_used(hash).await {
        warn_throttled("Can't record that a maintenance bypass token was used", &error);
    }
}

/// Tell listeners a request passed. A failing listener doesn't stop the request.
async fn granted(kind: BypassKind, value: String) {
    if let Err(error) = (MaintenanceBypassGranted { kind, value }).dispatch().await {
        warn_throttled("A MaintenanceBypassGranted listener failed", &error);
    }
}

/// A bypass check's answer, where a check that fails counts as no bypass.
fn or_no_bypass<T: Default>(result: laravel::Result<T>) -> T {
    result.unwrap_or_else(|error| {
        warn_throttled("Can't check a maintenance bypass", &error);
        T::default()
    })
}

/// Log a warning, at most once a minute per process, so a database outage doesn't flood the log.
fn warn_throttled(message: &str, error: &laravel::Error) {
    static LAST_WARNED: AtomicU64 = AtomicU64::new(0);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let last = LAST_WARNED.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 60 && last != 0 {
        return;
    }
    if LAST_WARNED
        .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
    {
        tracing::warn!(error = %error, "laravel-maintenance: {message}");
    }
}

/// The 503 response: JSON for clients that want it, the maintenance page for the rest.
fn unavailable(config: &MaintenanceConfig, request: &Request, downtime: &Downtime) -> laravel::Result<Response> {
    let response = if request.wants_json() {
        let message = downtime.message.as_deref().unwrap_or("Service Unavailable");
        Json(json!({ "message": message })).into_response()
    } else {
        let html = view(
            &config.view,
            data! {
                locale => lang::locale().replace('_', "-"),
                app_name => laravel::config().app.name.clone(),
                message => downtime.message.clone(),
                retry_after => downtime.retry_after,
                ends_at => downtime.ends_at.map(|ends_at| ends_at.to_string()),
            },
        )
        .render()?;
        html.into_response()
    };

    let mut response = response
        .with_status(StatusCode::SERVICE_UNAVAILABLE)
        .with_header("retry-after", downtime.retry_after.to_string());
    if let Some(refresh) = downtime.refresh {
        response = response.with_header("refresh", refresh.to_string());
    }

    Ok(response)
}
