use laravel::config::Section;
use laravel::cookie::Cookie;
use laravel::http::{Method, Next, Request, Response, middleware};
use laravel::prelude::*;
use serde_json::json;

use crate::config::MaintenanceConfig;
use crate::events::{BypassKind, MaintenanceBypassGranted};
use crate::maintenance::{self, Downtime};

/// Answers `503 Service Unavailable` while the application is in maintenance mode, unless the
/// request may pass: its path is in `except`, its IP is on the whitelist, or it carries a valid
/// token in the bypass cookie or header. It also serves the bypass URL,
/// `GET /{bypass_prefix}/{token}`, which sets the bypass cookie and redirects home.
///
/// The service provider adds it to the global middleware, so it runs before routing and
/// before the `web` group: the bypass cookie isn't encrypted, and the 503 page doesn't need a
/// session.
#[middleware]
pub async fn check_maintenance_mode(
    config: Section<MaintenanceConfig>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(token) = bypass_url_token(&config, &request) {
        return bypass(&config, &token).await;
    }

    let Some(downtime) = maintenance::downtime().await? else {
        return Ok(next.run(request).await);
    };

    if config.except.iter().any(|pattern| request.resembles(pattern)) {
        return Ok(next.run(request).await);
    }

    let ip = request.ip();
    if maintenance::is_ip_allowed(ip).await? {
        granted(BypassKind::Ip, ip.to_string()).await?;
        return Ok(next.run(request).await);
    }

    if let Some(value) = request.cookie(&config.cookie_name)
        && token_is_valid(&value).await?
    {
        granted(BypassKind::Cookie, value).await?;
        return Ok(next.run(request).await);
    }

    if let Some(value) = request.header(config.header_name.as_str()).map(str::to_owned)
        && token_is_valid(&value).await?
    {
        granted(BypassKind::Header, value).await?;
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

/// Set the bypass cookie for a valid token and redirect home. An unknown token is a 404.
async fn bypass(config: &MaintenanceConfig, token: &str) -> laravel::Result<Response> {
    if !token_is_valid(token).await? {
        laravel::abort!(404);
    }

    granted(BypassKind::Url, token.to_owned()).await?;

    let cookie = Cookie::new(config.cookie_name.clone(), token)
        .path("/")
        .max_age(*config.cookie_lifetime)
        .http_only(true)
        .same_site(config.cookie_same_site);

    Ok(Redirect::to("/").with_cookie(cookie).into_response())
}

/// Whether a token exists and hasn't expired. A valid token is marked as used.
async fn token_is_valid(value: &str) -> laravel::Result<bool> {
    let Some(token) = maintenance::find_token(value).await? else {
        return Ok(false);
    };

    maintenance::mark_used(token).await?;
    Ok(true)
}

async fn granted(kind: BypassKind, value: String) -> laravel::Result<()> {
    MaintenanceBypassGranted { kind, value }.dispatch().await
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
