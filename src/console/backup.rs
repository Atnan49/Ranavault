use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use laravel::console::{Console, command};
use laravel::db::{self, AssertSqlSafe};
use serde_json::{Map, Value};

const CORE_TABLES: [&str; 7] = [
    "users",
    "organizations",
    "organization_members",
    "organization_invitations",
    "brand_kits",
    "events",
    "activity_logs",
];

#[derive(Debug)]
pub struct BackupVerifyReport {
    pub source_counts: BTreeMap<String, i64>,
    pub restored_counts: BTreeMap<String, i64>,
    pub broken_fk_count: i64,
    pub snapshot_bytes: usize,
}

pub async fn verify_logical_backup_restore() -> laravel::Result<BackupVerifyReport> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let schema_name = format!("restore_verify_{ms}");
    let snapshot_path = std::env::temp_dir().join(format!("ranavault-backup-{ms}.json"));

    let outcome = run_verify(&schema_name, &snapshot_path).await;

    let _ = tokio::fs::remove_file(&snapshot_path).await;
    if let Ok(conn) = db::default_connection() {
        let drop_sql = format!("DROP SCHEMA IF EXISTS {schema_name} CASCADE");
        let _ = conn.query(AssertSqlSafe(drop_sql)).statement().await;
    }

    outcome
}

async fn run_verify(
    schema_name: &str,
    snapshot_path: &std::path::Path,
) -> laravel::Result<BackupVerifyReport> {
    let conn = db::default_connection()?;
    let mut snapshot = Map::new();
    let mut source_counts = BTreeMap::new();

    for table in CORE_TABLES {
        // Safe: `table` comes exclusively from static CORE_TABLES whitelist.
        let export_sql = format!(
            "SELECT COALESCE(json_agg(t), '[]'::json)::text AS payload FROM public.{table} t"
        );
        let row = conn
            .query(AssertSqlSafe(export_sql))
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg(format!("failed to export table {table}")))?;
        let payload: String = row.try_get("payload")?;
        let parsed: Value = serde_json::from_str(&payload)
            .map_err(|err| laravel::Error::msg(format!("invalid JSON for {table}: {err}")))?;
        let row_count = parsed.as_array().map_or(0, |a| a.len() as i64);
        source_counts.insert(table.to_owned(), row_count);
        snapshot.insert(table.to_owned(), parsed);
    }

    let serialized = serde_json::to_vec(&Value::Object(snapshot))
        .map_err(|err| laravel::Error::msg(format!("serialize snapshot failed: {err}")))?;
    let snapshot_bytes = serialized.len();
    tokio::fs::write(snapshot_path, &serialized)
        .await
        .map_err(|err| laravel::Error::msg(format!("write snapshot failed: {err}")))?;

    let read_back = tokio::fs::read(snapshot_path)
        .await
        .map_err(|err| laravel::Error::msg(format!("read snapshot failed: {err}")))?;
    let restored_doc: Value = serde_json::from_slice(&read_back)
        .map_err(|err| laravel::Error::msg(format!("parse snapshot failed: {err}")))?;

    conn.query(AssertSqlSafe(format!("CREATE SCHEMA {schema_name}")))
        .statement()
        .await?;

    let mut restored_counts = BTreeMap::new();
    for table in CORE_TABLES {
        let create_sql = format!(
            "CREATE TABLE {schema_name}.{table} (LIKE public.{table} INCLUDING DEFAULTS)"
        );
        conn.query(AssertSqlSafe(create_sql)).statement().await?;

        let table_json = restored_doc
            .get(table)
            .ok_or_else(|| laravel::Error::msg(format!("missing table {table} in snapshot")))?;
        let table_payload = serde_json::to_string(table_json)
            .map_err(|err| laravel::Error::msg(format!("encode {table} failed: {err}")))?;

        let restore_sql = format!(
            "INSERT INTO {schema_name}.{table} SELECT * FROM json_populate_recordset(NULL::{schema_name}.{table}, $1::json)"
        );
        conn.query(AssertSqlSafe(restore_sql))
            .bind(table_payload)
            .statement()
            .await?;

        let count_sql = format!("SELECT COUNT(*) AS cnt FROM {schema_name}.{table}");
        let row = conn
            .query(AssertSqlSafe(count_sql))
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg(format!("count failed for {table}")))?;
        let cnt: i64 = row.try_get("cnt")?;
        restored_counts.insert(table.to_owned(), cnt);
    }

    let fk_sql = format!(
        "SELECT (SELECT COUNT(*) FROM {schema_name}.events e LEFT JOIN {schema_name}.organizations o ON o.id = e.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.organization_members m LEFT JOIN {schema_name}.organizations o ON o.id = m.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.organization_members m LEFT JOIN {schema_name}.users u ON u.id = m.user_id WHERE u.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.brand_kits b LEFT JOIN {schema_name}.organizations o ON o.id = b.organization_id WHERE o.id IS NULL) AS broken"
    );
    let fk_row = conn
        .query(AssertSqlSafe(fk_sql))
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("FK integrity check returned no row"))?;
    let broken_fk_count: i64 = fk_row.try_get("broken")?;

    Ok(BackupVerifyReport {
        source_counts,
        restored_counts,
        broken_fk_count,
        snapshot_bytes,
    })
}

/// Export core tables to a temporary logical snapshot, restore into an isolated schema, verify counts and FK integrity, and clean up.
#[command("db:backup-verify")]
pub async fn backup_verify_cmd(console: &mut Console) -> laravel::Result<()> {
    let report = verify_logical_backup_restore().await?;

    if report.source_counts != report.restored_counts || report.broken_fk_count != 0 {
        return Err(laravel::Error::msg(format!(
            "BACKUP & RESTORE VERIFY: FAIL (source={:?}, restored={:?}, broken_fk={})",
            report.source_counts, report.restored_counts, report.broken_fk_count
        )));
    }

    console.line(format!(
        "BACKUP & RESTORE VERIFY: PASS (tables={}, bytes={}, broken_fk={}, counts={:?})",
        report.source_counts.len(),
        report.snapshot_bytes,
        report.broken_fk_count,
        report.restored_counts
    ));

    Ok(())
}
