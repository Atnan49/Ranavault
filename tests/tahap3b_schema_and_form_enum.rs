use app::actions::form_fields::{ALLOWED_FIELD_TYPES, FormFieldInput, create_form_field};
use app::console::backup::verify_logical_backup_restore;
use app::models::{Announcement, Event, EventBrandingRevision, EventDocument, MediaFile, Organization};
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
fn allowed_field_types_match_original_spec() {
    assert_eq!(
        ALLOWED_FIELD_TYPES,
        [
            "teks_pendek",
            "teks_panjang",
            "angka",
            "pilihan_tunggal",
            "pilihan_ganda",
            "tanggal",
            "whatsapp",
            "unggah_berkas",
        ]
    );
}

#[laravel::test]
async fn form_fields_accept_new_enum_and_require_options_for_multi_choice(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Enum 3B",
            slug: "org-enum-3b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "enum3b",
            judul: "Enum Fest",
            status: "draf",
        })
        .await?;

        let no_opts = create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Pilih topik".to_owned(),
                jenis: "pilihan_ganda".to_owned(),
                wajib: false,
                opsi_json: json!([]),
            },
        )
        .await;
        assert!(no_opts.is_err(), "pilihan_ganda without options must fail 422");

        let ok_field = create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Bukti KTM".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: true,
                opsi_json: json!([]),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(ok_field.jenis, "unggah_berkas");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn form_fields_check_rejects_legacy_paragraf(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization { nama: "Org L1", slug: "org-l1-3b" }).await?;
        let ev = create!(Event { organization_id: org.id, subdomain: "l13b", judul: "L1", status: "draf" }).await?;
        let eid = ev.id as i64;
        let res = db::query!(
            "INSERT INTO form_fields (event_id, label, jenis, created_at, updated_at) VALUES ({eid}, 'Bad', 'paragraf', NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(res.is_err(), "paragraf must be rejected by CHECK");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn form_fields_check_rejects_legacy_email(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization { nama: "Org L2", slug: "org-l2-3b" }).await?;
        let ev = create!(Event { organization_id: org.id, subdomain: "l23b", judul: "L2", status: "draf" }).await?;
        let eid = ev.id as i64;
        let res = db::query!(
            "INSERT INTO form_fields (event_id, label, jenis, created_at, updated_at) VALUES ({eid}, 'Bad', 'email', NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(res.is_err(), "email must be rejected by CHECK");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn event_documents_constraints_and_org_cascade_delete(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Cascade 3B",
            slug: "org-cascade-3b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "cascade3b",
            judul: "Cascade Fest",
            status: "draf",
        })
        .await?;
        let media = create!(MediaFile {
            organization_id: org.id,
            public_token: "tok-cascade-3b-0123456789abcdef01",
            path: "documents/cascade-3b/rule.pdf",
            original_name: "rule.pdf",
            mime_type: "application/pdf",
            size_bytes: 128,
            is_public: true,
        })
        .await?;
        let doc = create!(EventDocument {
            event_id: ev.id,
            media_file_id: media.id,
            group_key: "rulebook",
            judul: "Rulebook Utama",
            versi: 1,
            akses: "umum",
        })
        .await?;
        let _ann = create!(Announcement {
            event_id: ev.id,
            judul: "Pengumuman Pembuka",
            isi: "Halo peserta",
            akses: "umum",
        })
        .await?;
        let _rev = create!(EventBrandingRevision {
            event_id: ev.id,
            versi: 1,
            snapshot_json: json!({ "gaya_linimasa": "kartu" }),
        })
        .await?;

        assert_eq!(doc.versi, 1);

        // Diamond cascade delete on organizations must succeed with ON DELETE NO ACTION.
        let oid = org.id as i64;
        db::query!("DELETE FROM organizations WHERE id = {oid}")
            .delete()
            .await?;

        Ok(())
    })
    .await
}

#[tokio::test]
async fn backup_verify_covers_all_22_domain_tables() -> laravel::Result<()> {
    let app = non_tx_app();
    let report = app.scope(verify_logical_backup_restore).await?;
    assert_eq!(report.source_counts.len(), 22);
    assert_eq!(report.source_counts, report.restored_counts);
    assert_eq!(report.broken_fk_count, 0);
    for table in ["event_documents", "announcements", "event_branding_revisions", "orders"] {
        assert!(
            report.source_counts.contains_key(table),
            "missing {table} in backup verify"
        );
    }
    Ok(())
}
