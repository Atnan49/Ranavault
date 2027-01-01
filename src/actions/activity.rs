use laravel::db::{self, Transaction};
use serde_json::Value;

pub async fn record_activity(
    organization_id: Option<u64>,
    actor_user_id: Option<u64>,
    aksi: &str,
    objek_tipe: &str,
    objek_id: Option<u64>,
    ringkasan: &str,
    metadata: Value,
) -> laravel::Result<()> {
    let now = laravel::now();
    let org_id = organization_id.map(|v| v as i64);
    let actor_id = actor_user_id.map(|v| v as i64);
    let target_id = objek_id.map(|v| v as i64);
    let meta = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".to_owned());

    db::query!(
        "INSERT INTO activity_logs (organization_id, actor_user_id, aksi, objek_tipe, objek_id, ringkasan, metadata, created_at) VALUES ({org_id}, {actor_id}, {aksi}, {objek_tipe}, {target_id}, {ringkasan}, {meta}::jsonb, {now})"
    )
    .statement()
    .await?;
    Ok(())
}

pub async fn record_activity_tx(
    tx: &mut Transaction<'_>,
    organization_id: Option<u64>,
    actor_user_id: Option<u64>,
    aksi: &str,
    objek_tipe: &str,
    objek_id: Option<u64>,
    ringkasan: &str,
    metadata: Value,
) -> laravel::Result<()> {
    let now = laravel::now();
    let org_id = organization_id.map(|v| v as i64);
    let actor_id = actor_user_id.map(|v| v as i64);
    let target_id = objek_id.map(|v| v as i64);
    let meta = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".to_owned());

    db::query!(
        tx,
        "INSERT INTO activity_logs (organization_id, actor_user_id, aksi, objek_tipe, objek_id, ringkasan, metadata, created_at) VALUES ({org_id}, {actor_id}, {aksi}, {objek_tipe}, {target_id}, {ringkasan}, {meta}::jsonb, {now})"
    )
    .statement()
    .await?;
    Ok(())
}
