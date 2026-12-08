use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("maintenance_settings", |table| {
            table.id();
            table.boolean("is_active").default(false);
            table.text("message").nullable();
            table.integer("retry_after").default(60);
            table.integer("refresh_after").nullable();
            table.timestamp("ends_at").nullable();
            table.timestamps();
        })
        .await
}
