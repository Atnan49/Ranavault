use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payments", |table| {
            table.id();
            table
                .foreign_id("registration_id")
                .constrained()
                .cascade_on_delete();
            table.string("berkas_bukti");
            table.string("mime_type");
            table.string("status").default("menunggu_verifikasi");
            table.timestamps();
        })
        .await
}
