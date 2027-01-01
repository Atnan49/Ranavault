use app::actions::activity::record_activity;
use app::console::backup::verify_logical_backup_restore;
use app::models::{BrandKit, Event, Organization, OrganizationMember, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn backup_and_restore_verify_matches_row_counts_and_cleans_up(
    _app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        name: "Backup Owner",
        email: "backup@kampus.test",
    })
    .await?;
    let org = create!(Organization {
        nama: "Org Backup",
        slug: "org-backup",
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
        subdomain: "backup-fest",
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

    let report = verify_logical_backup_restore().await?;

    assert_eq!(report.source_counts, report.restored_counts);
    assert!(report.source_counts.get("organizations").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("organization_members").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("brand_kits").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("events").copied().unwrap_or(0) >= 1);
    assert!(report.source_counts.get("activity_logs").copied().unwrap_or(0) >= 1);
    assert_eq!(report.broken_fk_count, 0);

    let leftover = db::query!(
        "SELECT COUNT(*) AS cnt FROM information_schema.schemata WHERE schema_name LIKE 'restore_verify_%'"
    )
    .select_one()
    .await?
    .expect("schema count");
    let cnt: i64 = leftover.try_get("cnt")?;
    assert_eq!(cnt, 0, "temporary restore_verify schema must be cleaned up");

    Ok(())
}
