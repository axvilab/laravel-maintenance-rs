mod support;

use laravel::config::database::ConnectionConfig;
use laravel::db::{self, values};
use laravel::testing::prelude::*;

use crate::support::on_each_database;

/// 0.1.0 stored tokens as they were. Upgrading hashes them, and they keep working.
async fn upgrading_from_0_1_hashes_stored_tokens(connection: ConnectionConfig) -> laravel::Result<()> {
    let app = support::unmigrated_app(connection, &[]);
    app.scope(async || {
        let connection = db::default_connection()?;
        connection
            .schema()
            .create("migrations", |table| {
                table.increments("id");
                table.string("migration");
                table.integer("batch");
            })
            .await?;
        for migration in [
            "2026_12_02_000001_create_maintenance_settings_table",
            "2026_12_02_000002_create_maintenance_ips_table",
            "2026_12_02_000003_create_maintenance_tokens_table",
        ] {
            db::table("migrations")
                .insert(values! { migration: migration, batch: 1 })
                .await?;
        }

        // The tokens table as 0.1.0 created it.
        connection
            .schema()
            .create("maintenance_tokens", |table| {
                table.id();
                table.string("name").unique();
                table.string("token").unique();
                table.timestamp("expires_at").nullable();
                table.timestamp("last_used_at").nullable();
                table.timestamps();
            })
            .await?;
        db::table("maintenance_tokens")
            .insert(values! { name: "deploy", token: "old-secret" })
            .await?;
        Ok::<(), laravel::Error>(())
    })
    .await?;

    app.command("migrate").await.assert_successful();

    app.scope(async || {
        assert!(laravel_maintenance::is_token_allowed("old-secret").await?);
        let token = laravel_maintenance::find_token("old-secret").await?.expect("the token");
        assert_eq!(token.name, "deploy");
        assert_eq!(token.token_hash, laravel_maintenance::hash_token("old-secret"));
        Ok(())
    })
    .await
}

on_each_database! {
    upgrading_from_0_1_hashes_stored_tokens => "maintenance_upgrade",
}
