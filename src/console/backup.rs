use std::collections::BTreeMap;

use laravel::console::{Console, command};
use laravel::db::{self, AssertSqlSafe};
use serde_json::{Map, Value};

const CORE_TABLES: [&str; 27] = [
    "users",
    "social_accounts",
    "organizations",
    "organization_members",
    "organization_invitations",
    "brand_kits",
    "templates",
    "media_files",
    "events",
    "event_brandings",
    "event_branding_revisions",
    "event_sections",
    "event_documents",
    "announcements",
    "categories",
    "price_waves",
    "form_fields",
    "participants",
    "participant_tokens",
    "registrations",
    "teams",
    "team_members",
    "registration_answers",
    "submissions",
    "payments",
    "event_reports",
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
    let suffix = laravel::str::uuid().simple().to_string();
    let schema_name = format!("restore_verify_{suffix}");

    let outcome = run_verify(&schema_name).await;

    if let Ok(conn) = db::default_connection() {
        let drop_sql = format!("DROP SCHEMA IF EXISTS {schema_name} CASCADE");
        let _ = conn.query(AssertSqlSafe(drop_sql)).statement().await;
    }

    outcome
}

async fn run_verify(schema_name: &str) -> laravel::Result<BackupVerifyReport> {
    // Export all tables from a single REPEATABLE READ snapshot in memory (never writes secrets to /tmp).
    let (snapshot_bytes, restored_doc, source_counts) = db::transaction(async |tx| {
        tx.query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .statement()
            .await?;

        let mut snapshot = Map::new();
        let mut counts = BTreeMap::new();

        for table in CORE_TABLES {
            // Safe: `table` comes exclusively from static CORE_TABLES whitelist.
            let export_sql = format!(
                "SELECT COALESCE(json_agg(t), '[]'::json)::text AS payload FROM public.{table} t"
            );
            let row = tx
                .query(AssertSqlSafe(export_sql))
                .select_one()
                .await?
                .ok_or_else(|| laravel::Error::msg(format!("failed to export table {table}")))?;
            let payload: String = row.try_get("payload")?;
            let parsed: Value = serde_json::from_str(&payload)
                .map_err(|err| laravel::Error::msg(format!("invalid JSON for {table}: {err}")))?;
            let row_count = parsed.as_array().map_or(0, |a| a.len() as i64);
            counts.insert(table.to_owned(), row_count);
            snapshot.insert(table.to_owned(), parsed);
        }

        let serialized = serde_json::to_vec(&Value::Object(snapshot))
            .map_err(|err| laravel::Error::msg(format!("serialize snapshot failed: {err}")))?;
        let doc: Value = serde_json::from_slice(&serialized)
            .map_err(|err| laravel::Error::msg(format!("parse snapshot failed: {err}")))?;

        Ok::<_, laravel::Error>((serialized.len(), doc, counts))
    })
    .await?;

    let conn = db::default_connection()?;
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
        "SELECT \
         (SELECT COUNT(*) FROM {schema_name}.social_accounts s LEFT JOIN {schema_name}.users u ON u.id = s.user_id WHERE u.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.media_files mf LEFT JOIN {schema_name}.organizations o ON o.id = mf.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.events e LEFT JOIN {schema_name}.organizations o ON o.id = e.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.events e LEFT JOIN {schema_name}.media_files mf ON mf.id = e.qris_media_id WHERE e.qris_media_id IS NOT NULL AND mf.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_brandings eb LEFT JOIN {schema_name}.events e ON e.id = eb.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_brandings eb LEFT JOIN {schema_name}.templates t ON t.slug = eb.template_slug WHERE t.slug IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_brandings eb LEFT JOIN {schema_name}.media_files mf ON mf.id = eb.logo_media_id WHERE eb.logo_media_id IS NOT NULL AND mf.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_brandings eb LEFT JOIN {schema_name}.media_files mf ON mf.id = eb.poster_media_id WHERE eb.poster_media_id IS NOT NULL AND mf.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_branding_revisions r LEFT JOIN {schema_name}.events e ON e.id = r.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_branding_revisions r LEFT JOIN {schema_name}.users u ON u.id = r.created_by_user_id WHERE r.created_by_user_id IS NOT NULL AND u.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_sections es LEFT JOIN {schema_name}.events e ON e.id = es.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_documents ed LEFT JOIN {schema_name}.events e ON e.id = ed.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_documents ed LEFT JOIN {schema_name}.media_files mf ON mf.id = ed.media_file_id WHERE mf.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.announcements an LEFT JOIN {schema_name}.events e ON e.id = an.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.categories c LEFT JOIN {schema_name}.events e ON e.id = c.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.categories c LEFT JOIN {schema_name}.media_files mf ON mf.id = c.image_media_id WHERE c.image_media_id IS NOT NULL AND mf.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.price_waves pw LEFT JOIN {schema_name}.categories c ON c.id = pw.category_id WHERE c.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.form_fields ff LEFT JOIN {schema_name}.events e ON e.id = ff.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.participants pt LEFT JOIN {schema_name}.events e ON e.id = pt.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.participant_tokens ptk LEFT JOIN {schema_name}.events e ON e.id = ptk.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.participant_tokens ptk LEFT JOIN {schema_name}.participants pt ON pt.id = ptk.participant_id WHERE pt.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.registrations r LEFT JOIN {schema_name}.events e ON e.id = r.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.registrations r LEFT JOIN {schema_name}.categories c ON c.id = r.category_id WHERE c.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.registrations r LEFT JOIN {schema_name}.participants pt ON pt.id = r.participant_id WHERE r.participant_id IS NOT NULL AND pt.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.teams tm LEFT JOIN {schema_name}.registrations r ON r.id = tm.registration_id WHERE r.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.teams tm LEFT JOIN {schema_name}.events e ON e.id = tm.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.team_members tmb LEFT JOIN {schema_name}.teams tm ON tm.id = tmb.team_id WHERE tm.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.registration_answers ra LEFT JOIN {schema_name}.registrations r ON r.id = ra.registration_id WHERE r.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.registration_answers ra LEFT JOIN {schema_name}.form_fields ff ON ff.id = ra.form_field_id WHERE ff.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.submissions sub LEFT JOIN {schema_name}.registrations r ON r.id = sub.registration_id WHERE r.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.submissions sub LEFT JOIN {schema_name}.events e ON e.id = sub.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.submissions sub LEFT JOIN {schema_name}.categories c ON c.id = sub.category_id WHERE c.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.payments p LEFT JOIN {schema_name}.registrations r ON r.id = p.registration_id WHERE r.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.payments p LEFT JOIN {schema_name}.users u ON u.id = p.diperiksa_oleh WHERE p.diperiksa_oleh IS NOT NULL AND u.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.event_reports er LEFT JOIN {schema_name}.events e ON e.id = er.event_id WHERE e.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.organization_members m LEFT JOIN {schema_name}.organizations o ON o.id = m.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.organization_members m LEFT JOIN {schema_name}.users u ON u.id = m.user_id WHERE u.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.organization_invitations i LEFT JOIN {schema_name}.organizations o ON o.id = i.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.organization_invitations i LEFT JOIN {schema_name}.users u ON u.id = i.invited_by_user_id WHERE u.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.brand_kits b LEFT JOIN {schema_name}.organizations o ON o.id = b.organization_id WHERE o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.activity_logs a LEFT JOIN {schema_name}.organizations o ON o.id = a.organization_id WHERE a.organization_id IS NOT NULL AND o.id IS NULL) + \
         (SELECT COUNT(*) FROM {schema_name}.activity_logs a LEFT JOIN {schema_name}.users u ON u.id = a.actor_user_id WHERE a.actor_user_id IS NOT NULL AND u.id IS NULL) \
         AS broken"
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

/// Export all 27 core tables from one REPEATABLE READ snapshot in memory, restore into an isolated UUID schema, verify counts and FK integrity, and clean up.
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
