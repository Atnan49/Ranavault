use app::console::backup::verify_logical_backup_restore;
use app::models::{
    Category, Event, Organization, Participant, ParticipantToken, Registration, Submission,
};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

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
            ("INERTIA_SSR", "false"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .create()
}

#[laravel::test]
async fn tahap4b_schema_constraints_and_unique_indexes_work(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Schema 4B",
            slug: "org-schema-4b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "sch4b",
            judul: "Schema 4B Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Web App",
            slug: Some("web-app".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 10,
            tautan_grup_wa: Some("https://chat.whatsapp.com/ABC12345".to_owned()),
        })
        .await?;
        assert_eq!(
            cat.tautan_grup_wa.as_deref(),
            Some("https://chat.whatsapp.com/ABC12345")
        );

        let pt = create!(Participant {
            event_id: ev.id,
            email: "andi@test.id",
            nama: "Andi",
        })
        .await?;

        let eid = ev.id as i64;
        let pid = pt.id as i64;
        let exp = laravel::now() + 1.hours();
        let now = laravel::now();

        // participant_tokens rejects invalid jenis.
        let bad_jenis = db::query!(
            "INSERT INTO participant_tokens (event_id, participant_id, jenis, token_hash, kedaluwarsa_pada, created_at) VALUES ({eid}, {pid}, 'invalid', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', {exp}, {now})"
        )
        .statement()
        .await;
        assert!(bad_jenis.is_err(), "participant_tokens must reject invalid jenis");

        // participant_tokens accepts valid row and rejects duplicate token_hash.
        let hash = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        create!(ParticipantToken {
            event_id: ev.id,
            participant_id: pt.id,
            jenis: "aktivasi",
            token_hash: hash,
            kedaluwarsa_pada: exp.clone(),
        })
        .await?;
        let dup_hash = db::query!(
            "INSERT INTO participant_tokens (event_id, participant_id, jenis, token_hash, kedaluwarsa_pada, created_at) VALUES ({eid}, {pid}, 'reset_sandi', {hash}, {exp}, {now})"
        )
        .statement()
        .await;
        assert!(dup_hash.is_err(), "participant_tokens must enforce unique token_hash");

        // submissions enforces unique registration_id.
        let reg = create!(Registration {
            event_id: ev.id,
            category_id: cat.id,
            participant_id: Some(pt.id),
            idempotency_key: "sch4b-1",
            nama: "Andi",
            email: "andi@test.id",
            status: "lunas",
            harga_saat_daftar: 50_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        create!(Submission {
            registration_id: reg.id,
            event_id: ev.id,
            category_id: cat.id,
            judul: "Karya 1",
        })
        .await?;
        let rid = reg.id as i64;
        let cid = cat.id as i64;
        let dup_sub = db::query!(
            "INSERT INTO submissions (registration_id, event_id, category_id, judul, created_at, updated_at) VALUES ({rid}, {eid}, {cid}, 'Karya 2', {now}, {now})"
        )
        .statement()
        .await;
        assert!(dup_sub.is_err(), "submissions must enforce unique registration_id");

        // Cascade delete removes everything cleanly.
        let oid = org.id as i64;
        db::query!("DELETE FROM organizations WHERE id = {oid}")
            .delete()
            .await?;
        assert!(ParticipantToken::first_where(ParticipantToken::event_id.eq(ev.id)).await?.is_none());

        Ok(())
    })
    .await
}

#[tokio::test]
async fn backup_verify_covers_all_27_tables_with_zero_broken_fks() -> laravel::Result<()> {
    let app = non_tx_app();
    let suffix = laravel::str::uuid().simple().to_string();
    let org_id = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Bkp 4B",
                slug: format!("org-bkp-4b-{}", &suffix[..8]),
            })
            .await?;
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: format!("b4b{}", &suffix[..8]),
                judul: "Bkp 4B Fest",
                status: "terbit",
                mode_akses_peserta: "dengan_akun",
            })
            .await?;
            let pt = create!(Participant {
                event_id: ev.id,
                email: "bkp4b@test.id",
                nama: "Bkp",
            })
            .await?;
            create!(ParticipantToken {
                event_id: ev.id,
                participant_id: pt.id,
                jenis: "aktivasi",
                token_hash: format!("{:0>64}", &suffix),
                kedaluwarsa_pada: laravel::now() + 1.hours(),
            })
            .await?;

            let report = verify_logical_backup_restore().await?;
            assert_eq!(report.source_counts.len(), 27);
            assert_eq!(report.source_counts, report.restored_counts);
            assert_eq!(report.broken_fk_count, 0);
            assert!(*report.source_counts.get("participant_tokens").unwrap() >= 1);

            Ok::<_, laravel::Error>(org.id as i64)
        })
        .await?;

    app.scope(async || {
        db::query!("DELETE FROM organizations WHERE id = {org_id}")
            .delete()
            .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}
