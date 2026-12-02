use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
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
