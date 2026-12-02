mod support;

use std::net::IpAddr;

use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp};
use laravel_maintenance::models::MaintenanceToken;
use laravel_maintenance::{DownOptions, Downtime};

use crate::support::on_each_database;

fn ip(value: &str) -> IpAddr {
    value.parse().unwrap()
}

fn in_hours(hours: i64) -> Timestamp {
    laravel::now().plus(hours.hours()).timestamp()
}

async fn is_up_by_default(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.scope(async || {
        assert!(!laravel_maintenance::is_down().await?);
        assert_eq!(laravel_maintenance::downtime().await?, None);
        Ok(())
    })
    .await
}

async fn enables_and_disables(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.scope(async || {
        laravel_maintenance::enable(DownOptions {
            message: Some("Deploying".into()),
            retry_after: 120,
            refresh: Some(30),
            ends_at: None,
        })
        .await?;
        assert_eq!(
            laravel_maintenance::downtime().await?,
            Some(Downtime {
                message: Some("Deploying".into()),
                retry_after: 120,
                refresh: Some(30),
                ends_at: None,
            })
        );

        laravel_maintenance::disable().await?;
        assert!(!laravel_maintenance::is_down().await?);

        laravel_maintenance::enable(DownOptions::default()).await?;
        let downtime = laravel_maintenance::downtime().await?.expect("down again");
        assert_eq!(
            (downtime.message, downtime.retry_after),
            (None, 60),
            "the old message is gone"
        );
        Ok(())
    })
    .await
}

async fn ends_by_itself(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.scope(async || {
        laravel_maintenance::enable(DownOptions {
            ends_at: Some(in_hours(1)),
            ..DownOptions::default()
        })
        .await?;
        assert!(laravel_maintenance::is_down().await?, "the end is in the future");
        Ok::<(), laravel::Error>(())
    })
    .await?;

    app.travel(2.hours());
    app.scope(async || {
        assert!(!laravel_maintenance::is_down().await?, "the end has passed");
        let setting = laravel_maintenance::status().await?.setting.expect("the row exists");
        assert!(!setting.is_active, "the row is turned off, not only the answer");
        assert_eq!(setting.ends_at, None);
        Ok(())
    })
    .await
}

async fn manages_the_ip_whitelist(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.scope(async || {
        let office = ip("192.168.1.1");
        assert!(!laravel_maintenance::is_ip_allowed(office).await?);

        laravel_maintenance::add_ip(office, Some("Office".into()), None).await?;
        assert!(
            laravel_maintenance::is_ip_allowed(office).await?,
            "the cache was forgotten"
        );
        laravel_maintenance::add_ip(office, Some("Home".into()), None).await?;
        let ips = laravel_maintenance::status().await?.ips;
        assert_eq!(ips.len(), 1, "adding an IP again updates it");
        assert_eq!(ips[0].label.as_deref(), Some("Home"));

        laravel_maintenance::add_ip(ip("::1"), None, None).await?;
        assert!(
            laravel_maintenance::is_ip_allowed(ip("0:0:0:0:0:0:0:1")).await?,
            "IPv6 is normalized"
        );

        assert!(laravel_maintenance::remove_ip(office).await?);
        assert!(!laravel_maintenance::remove_ip(office).await?, "already gone");
        assert!(!laravel_maintenance::is_ip_allowed(office).await?);
        Ok(())
    })
    .await
}

async fn expired_ips_are_not_allowed(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[("MAINTENANCE_CACHE", "false")]).await;
    app.scope(async || {
        let office = ip("10.0.0.1");
        laravel_maintenance::add_ip(office, None, Some(in_hours(1))).await?;
        assert!(laravel_maintenance::is_ip_allowed(office).await?);
        Ok::<(), laravel::Error>(())
    })
    .await?;

    app.travel(2.hours());
    app.scope(async || {
        assert!(!laravel_maintenance::is_ip_allowed(ip("10.0.0.1")).await?);
        assert!(laravel_maintenance::status().await?.ips.is_empty());
        Ok(())
    })
    .await
}

async fn manages_tokens(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.scope(async || {
        laravel_maintenance::add_token("deploy", "secret-1", None).await?;
        assert_eq!(
            laravel_maintenance::find_token("secret-1")
                .await?
                .map(|token| token.name),
            Some("deploy".into())
        );

        laravel_maintenance::add_token("deploy", "secret-2", None).await?;
        assert!(
            laravel_maintenance::find_token("secret-1").await?.is_none(),
            "the value was replaced"
        );
        assert!(laravel_maintenance::find_token("secret-2").await?.is_some());
        assert_eq!(MaintenanceToken::query().count().await?, 1);

        assert!(laravel_maintenance::revoke_token("deploy").await?);
        assert!(!laravel_maintenance::revoke_token("deploy").await?, "already gone");
        assert!(laravel_maintenance::find_token("secret-2").await?.is_none());
        Ok(())
    })
    .await
}

async fn expired_tokens_are_not_found(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;
    app.scope(async || {
        laravel_maintenance::add_token("temp", "short-lived", Some(in_hours(1))).await?;
        assert!(laravel_maintenance::find_token("short-lived").await?.is_some());
        Ok::<(), laravel::Error>(())
    })
    .await?;

    app.travel(2.hours());
    app.scope(async || {
        assert!(laravel_maintenance::find_token("short-lived").await?.is_none());
        assert!(laravel_maintenance::status().await?.tokens.is_empty());
        Ok(())
    })
    .await
}

on_each_database! {
    is_up_by_default => "maintenance_up_by_default",
    enables_and_disables => "maintenance_enable",
    ends_by_itself => "maintenance_ends",
    manages_the_ip_whitelist => "maintenance_ips",
    expired_ips_are_not_allowed => "maintenance_expired_ips",
    manages_tokens => "maintenance_tokens",
    expired_tokens_are_not_found => "maintenance_expired_tokens",
}
