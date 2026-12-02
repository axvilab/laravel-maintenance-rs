mod support;

use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;
use laravel::time::Dates;
use laravel_maintenance::DownOptions;
use laravel_maintenance::models::MaintenanceToken;

use crate::support::on_each_database;

async fn down(app: &Application, options: DownOptions) -> laravel::Result<()> {
    app.scope(async || laravel_maintenance::enable(options).await).await
}

async fn add_token(app: &Application, name: &str, token: &str) -> laravel::Result<()> {
    app.scope(async || laravel_maintenance::add_token(name, token, None).await)
        .await
}

async fn passes_through_while_up(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.get("/").await.assert_ok().assert_see("home");
    Ok(())
}

async fn answers_503_while_down(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(
        &app,
        DownOptions {
            message: Some("Back at 3am".into()),
            retry_after: 120,
            refresh: Some(15),
            ..DownOptions::default()
        },
    )
    .await?;

    app.get("/")
        .await
        .assert_status(503)
        .assert_header("retry-after", "120")
        .assert_header("refresh", "15")
        .assert_see("Under Maintenance")
        .assert_see("Back at 3am")
        .assert_dont_see("home");
    app.get("/no-such-page").await.assert_status(503);
    Ok(())
}

async fn answers_json_to_api_clients(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;

    app.get("/")
        .header("accept", "application/json")
        .await
        .assert_status(503)
        .assert_header("retry-after", "60")
        .assert_json_path("message", "Service Unavailable");
    Ok(())
}

async fn shows_the_countdown_until_the_end(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    let ends_at: laravel::time::Timestamp = "2099-01-01T03:00:00Z".parse()?;
    down(
        &app,
        DownOptions {
            ends_at: Some(ends_at),
            ..DownOptions::default()
        },
    )
    .await?;

    app.get("/")
        .await
        .assert_status(503)
        .assert_see("Back online in")
        .assert_see("2099-01-01T03:00:00Z");
    Ok(())
}

async fn lets_whitelisted_ips_through(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;
    app.scope(async || laravel_maintenance::add_ip([203, 0, 113, 7].into(), None, None).await)
        .await?;

    app.get("/").with_ip([203, 0, 113, 7]).await.assert_ok();
    app.get("/").with_ip([203, 0, 113, 8]).await.assert_status(503);
    Ok(())
}

async fn lets_tokens_through_in_the_header(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "api", "header-secret").await?;

    app.get("/")
        .header("x-maintenance-token", "header-secret")
        .await
        .assert_ok();
    app.get("/")
        .header("x-maintenance-token", "wrong")
        .await
        .assert_status(503);

    app.scope(async || laravel_maintenance::revoke_token("api").await)
        .await?;
    app.get("/")
        .header("x-maintenance-token", "header-secret")
        .await
        .assert_status(503);
    Ok(())
}

async fn marks_tokens_used_once_a_minute(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "api", "header-secret").await?;
    app.freeze_second();

    let last_used = async || {
        app.scope(async || laravel_maintenance::find_token("header-secret").await)
            .await
            .map(|token| token.and_then(|token: MaintenanceToken| token.last_used_at))
    };
    let request = async || {
        app.get("/")
            .header("x-maintenance-token", "header-secret")
            .await
            .assert_ok();
    };

    request().await;
    let first = last_used().await?.expect("the token is marked as used");

    app.travel(30.seconds());
    request().await;
    assert_eq!(last_used().await?, Some(first), "not written again within a minute");

    app.travel(31.seconds());
    request().await;
    assert!(
        last_used().await?.expect("still used") > first,
        "written again after a minute"
    );
    Ok(())
}

async fn the_cookie_holds_no_token(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "dev", "cookie-secret").await?;

    app.get("/")
        .cookie("laravel_maintenance", "cookie-secret")
        .await
        .assert_status(503);

    let bypass = app.get("/maintenance/cookie-secret").await;
    let set_cookie = bypass.header("set-cookie").expect("a cookie is set").to_owned();
    assert!(!set_cookie.contains("cookie-secret"), "{set_cookie}");
    assert!(
        !set_cookie.contains(&laravel_maintenance::hash_token("cookie-secret")),
        "the hash is encrypted too: {set_cookie}"
    );
    app.get("/").with_cookies_from(&bypass).await.assert_ok();

    app.scope(async || laravel_maintenance::revoke_token("dev").await)
        .await?;
    app.get("/").with_cookies_from(&bypass).await.assert_status(503);
    Ok(())
}

async fn the_bypass_url_sets_the_cookie(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "dev", "url-secret").await?;

    let bypass = app.get("/maintenance/url-secret").await;
    bypass
        .assert_redirect_to("/")
        .assert_cookie_present("laravel_maintenance");
    let set_cookie = bypass.header("set-cookie").expect("a cookie is set").to_owned();
    assert!(set_cookie.contains("SameSite=Lax"), "{set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("Max-Age=43200"), "12 hours: {set_cookie}");

    app.get("/").with_cookies_from(&bypass).await.assert_ok();

    app.get("/maintenance/wrong").await.assert_status(404);
    Ok(())
}

async fn the_bypass_cookie_settings_apply(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(
        connection,
        &[
            ("MAINTENANCE_BYPASS_PREFIX", "let-me-in"),
            ("MAINTENANCE_COOKIE", "skip_maintenance"),
            ("MAINTENANCE_COOKIE_SAME_SITE", "strict"),
        ],
    )
    .await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "dev", "url-secret").await?;

    let bypass = app.get("/let-me-in/url-secret").await;
    bypass.assert_cookie_present("skip_maintenance");
    let set_cookie = bypass.header("set-cookie").expect("a cookie is set").to_owned();
    assert!(set_cookie.contains("SameSite=Strict"), "{set_cookie}");

    app.get("/maintenance/url-secret").await.assert_status(503);
    Ok(())
}

async fn the_bypass_url_can_be_turned_off(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("MAINTENANCE_BYPASS_ROUTE", "false")]).await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "dev", "url-secret").await?;

    app.get("/maintenance/url-secret").await.assert_status(503);
    Ok(())
}

async fn excluded_paths_pass(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("MAINTENANCE_EXCEPT", "health,webhooks/*")]).await;
    down(&app, DownOptions::default()).await?;

    app.get("/health").await.assert_ok().assert_see("ok");
    app.get("/").await.assert_status(503);
    Ok(())
}

async fn works_without_the_cache(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("MAINTENANCE_CACHE", "false")]).await;
    down(&app, DownOptions::default()).await?;
    app.get("/").await.assert_status(503);

    app.scope(async || laravel_maintenance::disable().await).await?;
    app.get("/").await.assert_ok();
    Ok(())
}

/// The cache outlives the expiry here, so the second request reads cached entries.
async fn cached_entries_expire_on_time(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("MAINTENANCE_CACHE_TTL", "3600")]).await;
    down(&app, DownOptions::default()).await?;
    app.scope(async || {
        let expires_at = laravel::now().plus(30.minutes()).timestamp();
        laravel_maintenance::add_ip([203, 0, 113, 7].into(), None, Some(expires_at)).await?;
        laravel_maintenance::add_token("temp", "short-lived", Some(expires_at)).await
    })
    .await?;

    app.get("/").with_ip([203, 0, 113, 7]).await.assert_ok();
    app.get("/")
        .header("x-maintenance-token", "short-lived")
        .await
        .assert_ok();

    app.travel(31.minutes());
    app.get("/").with_ip([203, 0, 113, 7]).await.assert_status(503);
    app.get("/")
        .header("x-maintenance-token", "short-lived")
        .await
        .assert_status(503);
    Ok(())
}

async fn the_bypass_url_is_left_to_the_app_while_up(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    add_token(&app, "dev", "url-secret").await?;

    app.get("/maintenance/url-secret")
        .await
        .assert_status(404)
        .assert_cookie_missing("laravel_maintenance");
    Ok(())
}

async fn passes_through_without_its_tables(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::unmigrated_app(connection, &[]);
    app.get("/").await.assert_ok().assert_see("home");
    app.get("/maintenance/anything").await.assert_status(404);
    Ok(())
}

/// Once the application is known to be down, a bypass check that fails means no bypass: the
/// request gets the 503 page, not a 500 and not the site.
async fn a_failing_bypass_check_answers_503(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    down(&app, DownOptions::default()).await?;
    add_token(&app, "api", "header-secret").await?;
    app.scope(async || {
        let connection = laravel::db::default_connection()?;
        connection.schema().drop("maintenance_ips").await?;
        connection.schema().drop("maintenance_tokens").await?;
        laravel_maintenance::flush_cache().await
    })
    .await?;

    app.get("/").await.assert_status(503).assert_see("Under Maintenance");
    app.get("/")
        .header("x-maintenance-token", "header-secret")
        .await
        .assert_status(503);
    app.get("/maintenance/header-secret").await.assert_status(503);
    Ok(())
}

on_each_database! {
    passes_through_while_up => "maintenance_http_up",
    answers_503_while_down => "maintenance_http_down",
    answers_json_to_api_clients => "maintenance_http_json",
    shows_the_countdown_until_the_end => "maintenance_http_countdown",
    lets_whitelisted_ips_through => "maintenance_http_ip",
    lets_tokens_through_in_the_header => "maintenance_http_header",
    marks_tokens_used_once_a_minute => "maintenance_http_used",
    the_cookie_holds_no_token => "maintenance_http_cookie",
    the_bypass_url_is_left_to_the_app_while_up => "maintenance_http_bypass_up",
    cached_entries_expire_on_time => "maintenance_http_cached_expiry",
    passes_through_without_its_tables => "maintenance_http_no_tables",
    a_failing_bypass_check_answers_503 => "maintenance_http_failing_check",
    the_bypass_url_sets_the_cookie => "maintenance_http_bypass",
    the_bypass_cookie_settings_apply => "maintenance_http_bypass_settings",
    the_bypass_url_can_be_turned_off => "maintenance_http_bypass_off",
    excluded_paths_pass => "maintenance_http_except",
    works_without_the_cache => "maintenance_http_no_cache",
}
