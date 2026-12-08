use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("maintenance_ips", |table| {
            table.id();
            table.string("ip").length(45).unique();
            table.string("label").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamps();
        })
        .await
}
