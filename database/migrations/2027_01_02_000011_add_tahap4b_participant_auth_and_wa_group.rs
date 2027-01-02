use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("categories", |table| {
            table.string("tautan_grup_wa").length(512).nullable();
        })
        .await?;

    tx.schema()
        .create("participant_tokens", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table
                .foreign_id("participant_id")
                .constrained()
                .cascade_on_delete();
            table.string("jenis").length(16);
            table.string("token_hash").length(64).unique();
            table.timestamp("kedaluwarsa_pada");
            table.timestamp("digunakan_pada").nullable();
            table.timestamp("created_at");
        })
        .await?;

    tx.query(
        "ALTER TABLE participant_tokens ADD CONSTRAINT participant_tokens_jenis_check CHECK (jenis IN ('aktivasi','reset_sandi'))",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX participant_tokens_participant_jenis_idx ON participant_tokens (participant_id, jenis)",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE UNIQUE INDEX submissions_registration_uidx ON submissions (registration_id)",
    )
    .statement()
    .await?;

    Ok(())
}
