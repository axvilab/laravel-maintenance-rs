mod support;

use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;

use crate::support::on_each_database;

async fn down_and_up(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;

    app.command(
        "maintenance:down --message=Deploying --retry=120 --allow=10.0.0.1 --allow=10.0.0.2 --secret=let-me-in",
    )
    .await
    .assert_successful()
    .assert_error_output_contains("maintenance mode");
    app.scope(async || {
        let downtime = laravel_maintenance::downtime().await?.expect("down");
        assert_eq!(downtime.message.as_deref(), Some("Deploying"));
        assert_eq!(downtime.retry_after, 120);
        assert!(laravel_maintenance::is_ip_allowed([10, 0, 0, 2].into()).await?);
        let token = laravel_maintenance::find_token("let-me-in").await?.expect("the token");
        assert_eq!(token.name, "bypass");
        Ok::<(), laravel::Error>(())
    })
    .await?;

    app.command("maintenance:status")
        .await
        .assert_successful()
        .assert_output_contains("Deploying")
        .assert_output_contains("10.0.0.1")
        .assert_output_contains("bypass")
        .assert_output_missing("let-me-in");

    app.command("maintenance:up")
        .await
        .assert_successful()
        .assert_error_output_contains("live");
    app.scope(async || {
        assert!(!laravel_maintenance::is_down().await?);
        Ok(())
    })
    .await
}

async fn down_with_an_end_time(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;

    app.command("maintenance:down --ends-at=2099-01-01T05:00:00+02:00")
        .await
        .assert_successful();
    app.command("maintenance:down --ends-at=tomorrow").await.assert_failed();
    app.scope(async || {
        let downtime = laravel_maintenance::downtime().await?.expect("down");
        assert_eq!(downtime.ends_at, Some("2099-01-01T03:00:00Z".parse()?));
        Ok::<(), laravel::Error>(())
    })
    .await?;

    app.command(r#"maintenance:down --ends-at="2099-01-01 03:00:00""#)
        .await
        .assert_successful();
    app.scope(async || {
        let downtime = laravel_maintenance::downtime().await?.expect("down");
        assert_eq!(downtime.ends_at, Some("2099-01-01T03:00:00Z".parse()?), "read as UTC");
        Ok(())
    })
    .await
}

async fn manages_ips(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;

    app.command("maintenance:ip list")
        .await
        .assert_successful()
        .assert_error_output_contains("No whitelisted IPs");
    app.command("maintenance:ip add 192.168.1.50 --label=Laptop")
        .await
        .assert_successful();
    app.command("maintenance:ip list")
        .await
        .assert_successful()
        .assert_output_contains("192.168.1.50")
        .assert_output_contains("Laptop");
    app.command("maintenance:ip add").await.assert_exit_code(1);
    app.command("maintenance:ip add not-an-ip").await.assert_failed();
    app.command("maintenance:ip block 192.168.1.50").await.assert_failed();

    app.command("maintenance:ip remove 192.168.1.50")
        .await
        .assert_successful()
        .assert_error_output_contains("removed");
    app.command("maintenance:ip remove 192.168.1.50")
        .await
        .assert_successful()
        .assert_error_output_contains("was not on the whitelist");
    Ok(())
}

async fn manages_tokens(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::app(connection, &[]).await;

    app.command("maintenance:token add dev abc123")
        .await
        .assert_successful()
        .assert_output_contains("abc123");
    let added = app.command("maintenance:token add generated").await;
    added
        .assert_successful()
        .assert_error_output_contains("can't be shown again");
    let generated = added
        .output()
        .lines()
        .find_map(|line| line.strip_prefix("Token value: "))
        .expect("the value is printed")
        .trim()
        .to_owned();
    assert_eq!(generated.len(), 36, "a UUID");
    app.command("maintenance:token list")
        .await
        .assert_successful()
        .assert_output_contains("dev")
        .assert_output_contains("generated")
        .assert_output_missing("abc123")
        .assert_output_missing(&generated);
    app.scope(async || {
        assert!(laravel_maintenance::is_token_allowed(&generated).await?);
        assert!(laravel_maintenance::is_token_allowed("abc123").await?);
        Ok::<(), laravel::Error>(())
    })
    .await?;
    app.command("maintenance:token add").await.assert_exit_code(1);

    app.command("maintenance:token revoke dev")
        .await
        .assert_successful()
        .assert_error_output_contains("revoked");
    app.command("maintenance:token revoke dev")
        .await
        .assert_successful()
        .assert_error_output_contains("was not found");
    Ok(())
}

on_each_database! {
    down_and_up => "maintenance_cli_down",
    down_with_an_end_time => "maintenance_cli_ends_at",
    manages_ips => "maintenance_cli_ips",
    manages_tokens => "maintenance_cli_tokens",
}
