use app::actions::subdomains::{SubdomainError, validate_subdomain};
use app::console::backup::verify_logical_backup_restore;
use app::models::{Category, Event, Organization, Template};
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

#[test]
fn validate_subdomain_accepts_valid_and_rejects_reserved_or_malformed() {
    assert_eq!(validate_subdomain("arkadia-2027").unwrap(), "arkadia-2027");
    assert_eq!(validate_subdomain("  ForumProduk  ").unwrap(), "forumproduk");

    assert!(matches!(validate_subdomain("ab"), Err(SubdomainError::InvalidFormat)));
    assert!(matches!(validate_subdomain("-bad"), Err(SubdomainError::InvalidFormat)));
    assert!(matches!(validate_subdomain("bad-"), Err(SubdomainError::InvalidFormat)));
    assert!(matches!(validate_subdomain("a--b"), Err(SubdomainError::InvalidFormat)));
    assert!(matches!(validate_subdomain("a_b"), Err(SubdomainError::InvalidFormat)));

    for reserved in [
        "admin",
        "bca",
        "ui",
        "ranavault",
        "suport",
        "whatsapp",
        "support",
        "api",
        "www",
        "mail",
    ] {
        assert_eq!(
            validate_subdomain(reserved),
            Err(SubdomainError::Reserved),
            "expected {reserved} to be reserved"
        );
    }
}

#[laravel::test]
async fn templates_seeded_with_three_data_templates(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let templates = Template::query().order_by(Template::slug.asc()).get().await?;
        let slugs: Vec<&str> = templates.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, vec!["komunitas", "lomba", "seminar"]);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn events_status_check_rejects_invalid_value(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Check Status",
            slug: "org-check-status-3a",
        })
        .await?;
        let org_id = org.id as i64;
        let res = db::query!(
            "INSERT INTO events (organization_id, subdomain, judul, status, created_at, updated_at) VALUES ({org_id}, 'bad-status', 'X', 'ngawur', NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(res.is_err(), "invalid events.status must fail CHECK");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn events_batas_bayar_check_rejects_invalid_hours(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Check Batas",
            slug: "org-check-batas-3a",
        })
        .await?;
        let org_id = org.id as i64;
        let res = db::query!(
            "INSERT INTO events (organization_id, subdomain, judul, status, batas_bayar_jam, created_at, updated_at) VALUES ({org_id}, 'bad-batas', 'X', 'draf', 7, NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(res.is_err(), "invalid events.batas_bayar_jam must fail CHECK");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn categories_team_bounds_check_rejects_invalid_range(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Check Team",
            slug: "org-check-team-3a",
        })
        .await?;
        let event = create!(Event {
            organization_id: org.id,
            subdomain: "valid-team-3a",
            judul: "Event Valid Team",
            status: "draf",
        })
        .await?;
        let event_id = event.id as i64;
        let res = db::query!(
            "INSERT INTO categories (event_id, nama, slug, harga, kuota, anggota_min, anggota_maks, created_at, updated_at) VALUES ({event_id}, 'Tim Salah', 'tim-salah', 0, 10, 3, 2, NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(res.is_err(), "anggota_maks < anggota_min must fail CHECK");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn form_fields_jenis_check_rejects_password_type(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Check Form",
            slug: "org-check-form-3a",
        })
        .await?;
        let event = create!(Event {
            organization_id: org.id,
            subdomain: "valid-form-3a",
            judul: "Event Valid Form",
            status: "draf",
        })
        .await?;
        let _cat = create!(Category {
            event_id: event.id,
            nama: "Solo",
            harga: 0,
            kuota: 10,
        })
        .await?;
        let event_id = event.id as i64;
        let res = db::query!(
            "INSERT INTO form_fields (event_id, label, jenis, created_at, updated_at) VALUES ({event_id}, 'Pass', 'password', NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(res.is_err(), "form_fields.jenis = 'password' must fail CHECK");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn backup_verify_covers_all_18_domain_tables() -> laravel::Result<()> {
    let app = non_tx_app();
    let report = app.scope(verify_logical_backup_restore).await?;
    assert_eq!(report.source_counts.len(), 26);
    assert_eq!(report.source_counts, report.restored_counts);
    assert_eq!(report.broken_fk_count, 0);
    for table in [
        "templates",
        "media_files",
        "event_brandings",
        "event_branding_revisions",
        "event_sections",
        "event_documents",
        "announcements",
        "price_waves",
        "form_fields",
        "event_reports",
    ] {
        assert!(
            report.source_counts.contains_key(table),
            "missing {table} in backup verify"
        );
    }
    Ok(())
}
