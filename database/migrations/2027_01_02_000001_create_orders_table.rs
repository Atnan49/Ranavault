use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("events", |table| {
            table.string("paket").length(20).default("gratis");
        })
        .await?;

    // Events published before packages existed keep every feature they already use...
    tx.query("UPDATE events SET paket = 'lama' WHERE status <> 'draf'")
        .statement()
        .await?;
    tx.query(
        "ALTER TABLE events ADD CONSTRAINT events_paket_check CHECK (paket IN ('gratis','per_event','tahunan','lama'))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("orders", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().restrict_on_delete();
            table.foreign_id("event_id").nullable().constrained().null_on_delete();
            table
                .foreign_id("created_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("kode").length(50).unique();
            table.string("paket").length(20);
            table.integer("jumlah");
            table.string("status").length(20).default("menunggu");
            table.boolean("is_production");
            table.text("bayar_url").nullable();
            table.string("midtrans_transaction_id").nullable();
            table.string("metode_bayar").nullable();
            table.timestamp("kedaluwarsa_pada");
            table.timestamp("dibayar_pada").nullable();
            table.timestamp("berlaku_sampai").nullable();
            table.timestamps();

            table.index(["organization_id", "status"]);
            table.index(["event_id", "status"]);
        })
        .await?;

    tx.query("ALTER TABLE orders ADD CONSTRAINT orders_paket_check CHECK (paket IN ('per_event','tahunan'))")
        .statement()
        .await?;
    tx.query("ALTER TABLE orders ADD CONSTRAINT orders_status_check CHECK (status IN ('menunggu','lunas','gagal','kedaluwarsa','dikembalikan'))")
        .statement()
        .await?;
    tx.query("ALTER TABLE orders ADD CONSTRAINT orders_jumlah_check CHECK (jumlah > 0)")
        .statement()
        .await?;

    Ok(())
}
