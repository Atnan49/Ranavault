use app::actions::activity::record_activity;
use app::console::backup::verify_logical_backup_restore;
use app::models::{BrandKit, Event, Organization, OrganizationMember, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

fn non_tx_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
            ("QUEUE_CONNECTION", "database"),
            ("MAIL_MAILER", "log"),
            ("DB_MAX_CONNECTIONS", "10"),
            ("INERTIA_SSR", "false"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .create()
}

#[tokio::test]
async fn backup_and_restore_verify_matches_row_counts_and_cleans_up() -> laravel::Result<()> {
    let app = non_tx_app();
    let tag = laravel::str::uuid().simple().to_string();

    let (owner_id, org_id) = app
        .scope(async || {
            let owner = create!(User::factory() {
                name: "Backup Owner",
                email: format!("backup-{tag}@kampus.test"),
            })
            .await?;
            let org = create!(Organization {
                nama: "Org Backup",
                slug: format!("org-backup-{tag}"),
            })
            .await?;
            create!(OrganizationMember {
                organization_id: org.id,
                user_id: owner.id,
                peran: "pemilik",
            })
            .await?;
            create!(BrandKit {
                organization_id: org.id,
                nama_penyelenggara: Some("Org Backup".to_owned()),
                warna_utama: "#2F5BD8",
                font_pasangan: "inter",
            })
            .await?;
            create!(Event {
                organization_id: org.id,
                subdomain: format!("bk-{tag}"),
                judul: "Backup Fest 2027",
                status: "terbit",
            })
            .await?;
            record_activity(
                Some(org.id),
                Some(owner.id),
                "org.created",
                "organization",
                Some(org.id),
                "Org dibuat untuk uji backup",
                json!({}),
            )
            .await?;
            Ok::<(u64, u64), laravel::Error>((owner.id, org.id))
        })
        .await?;

    let report_res = app.scope(verify_logical_backup_restore).await;

    let leftover_cnt: i64 = app
        .scope(async || {
            let oid = org_id as i64;
            let uid = owner_id as i64;
            let _ = db::query!("DELETE FROM organizations WHERE id = {oid}")
                .delete()
                .await;
            let _ = db::query!("DELETE FROM users WHERE id = {uid}")
                .delete()
                .await;
            let leftover = db::query!(
                "SELECT COUNT(*) AS cnt FROM information_schema.schemata WHERE schema_name LIKE 'restore_verify_%'"
            )
            .select_one()
            .await?
            .expect("schema count");
            leftover.try_get("cnt")
        })
        .await?;

    let report = report_res?;
    assert_eq!(report.source_counts, report.restored_counts);
    assert_eq!(report.source_counts.len(), 22);
    assert!(report.source_counts.contains_key("social_accounts"));
    assert!(report.source_counts.contains_key("templates"));
    assert!(report.source_counts.contains_key("media_files"));
    assert!(report.source_counts.contains_key("event_brandings"));
    assert!(report.source_counts.contains_key("event_branding_revisions"));
    assert!(report.source_counts.contains_key("event_sections"));
    assert!(report.source_counts.contains_key("event_documents"));
    assert!(report.source_counts.contains_key("announcements"));
    assert!(report.source_counts.contains_key("categories"));
    assert!(report.source_counts.contains_key("price_waves"));
    assert!(report.source_counts.contains_key("form_fields"));
    assert!(report.source_counts.contains_key("registrations"));
    assert!(report.source_counts.contains_key("payments"));
    assert!(report.source_counts.contains_key("orders"));
    assert!(report.source_counts.contains_key("event_reports"));
    assert!(report.source_counts.get("organizations").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("organization_members").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("brand_kits").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("events").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("activity_logs").copied().unwrap_or(0) >= 1);
    assert_eq!(report.broken_fk_count, 0);
    assert_eq!(leftover_cnt, 0, "temporary restore_verify schema must be cleaned up");

    Ok(())
}
