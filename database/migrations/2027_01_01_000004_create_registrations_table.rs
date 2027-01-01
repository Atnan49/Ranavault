use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("registrations", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("category_id").constrained().cascade_on_delete();
            table.string("idempotency_key");
            table.string("nama");
            table.string("email");
            table.string("status").default("menunggu_bayar");
            table.integer("harga_saat_daftar");
            table.timestamp("kedaluwarsa_pada");
            table.timestamp("bukti_diunggah_pada").nullable();
            table.timestamp("kuota_dilepas_pada").nullable();
            table.timestamps();

            table.unique(["event_id", "idempotency_key"]);
        })
        .await
}
