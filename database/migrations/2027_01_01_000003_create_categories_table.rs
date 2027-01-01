use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("nama");
            table.integer("harga");
            table.integer("kuota");
            table.integer("terisi").default(0);
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE categories ADD CONSTRAINT categories_terisi_bounds CHECK (terisi >= 0 AND terisi <= kuota)",
    )
    .statement()
    .await?;

    Ok(())
}
