use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |table| {
            table.id();
            table.string("subdomain").unique();
            table.string("judul");
            table.string("status").default("draf");
            table.timestamps();
        })
        .await
}
