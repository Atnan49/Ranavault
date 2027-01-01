use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let row = tx
        .query("SELECT COUNT(*) AS cnt FROM events")
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("Failed to count legacy events rows"))?;
    let count: i64 = row.try_get("cnt")?;

    if count > 0 {
        return Err(laravel::Error::msg(format!(
            "Found {count} legacy row(s) in `events` without `organization_id`. Run `/var/www/bin/ranavault tahap1:cleanup` before migrating."
        )));
    }

    tx.schema()
        .alter("events", |table| {
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.index(["organization_id"]);
        })
        .await
}
