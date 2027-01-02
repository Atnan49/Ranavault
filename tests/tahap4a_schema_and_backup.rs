use app::console::backup::verify_logical_backup_restore;
use app::models::{
    Category, Event, FormField, Organization, Participant, Payment, Registration,
    RegistrationAnswer, Submission, Team, TeamMember, User,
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
            ("DB_MAX_CONNECTIONS", "10"),
            ("INERTIA_SSR", "false"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .create()
}

#[laravel::test]
async fn tahap4a_tables_constraints_and_org_cascade_delete_work(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Tahap 4A",
            slug: "org-tahap-4a-schema",
        })
        .await?;
        let user = create!(User {
            name: "Reviewer 4A",
            email: "reviewer4a@example.test",
            password: "hashed-password",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "schema4a",
            judul: "Schema 4A Fest",
            status: "terbit",
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Web Dev",
            slug: Some("web-dev".to_owned()),
            jenis: "tim",
            anggota_min: 1,
            anggota_maks: 3,
            harga: 85_000,
            kuota: 10,
        })
        .await?;
        let field = create!(FormField {
            event_id: ev.id,
            label: "Asal Komunitas",
            jenis: "teks_pendek",
            wajib: true,
        })
        .await?;
        let participant = create!(Participant {
            event_id: ev.id,
            email: "ketua4a@example.test",
            nama: "Raka Pratama",
            whatsapp: Some("081234567890".to_owned()),
            asal_instansi: Some("Universitas Nusantara".to_owned()),
        })
        .await?;
        let reg = create!(Registration {
            event_id: ev.id,
            category_id: cat.id,
            participant_id: Some(participant.id),
            idempotency_key: "idem-schema-4a",
            nomor_pendaftaran: Some("SCH-2027-042".to_owned()),
            status_token: Some("tok_schema_4a_abcdefghijklmnopqrstuvwxyz12".to_owned()),
            nama: "Raka Pratama",
            email: "ketua4a@example.test",
            whatsapp: Some("081234567890".to_owned()),
            asal_instansi: Some("Universitas Nusantara".to_owned()),
            status: "menunggu_bayar",
            harga_saat_daftar: 85_000,
            kode_unik: 42,
            persetujuan_data: true,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        let team = create!(Team {
            registration_id: reg.id,
            event_id: ev.id,
            nama_tim: "Tim Raka",
            asal_instansi: "Universitas Nusantara",
        })
        .await?;
        let _member = create!(TeamMember {
            team_id: team.id,
            nama: "Raka Pratama",
            email: "ketua4a@example.test",
            whatsapp: "081234567890",
            peran: "ketua",
            urutan: 0,
        })
        .await?;
        let _answer = create!(RegistrationAnswer {
            registration_id: reg.id,
            form_field_id: field.id,
            nilai_teks: Some("HMIF".to_owned()),
        })
        .await?;
        let _payment = create!(Payment {
            registration_id: reg.id,
            berkas_bukti: "proofs/test.png",
            mime_type: "image/png",
            metode: "transfer_bank",
            jumlah: 85_042,
            diperiksa_oleh: Some(user.id),
            status: "menunggu_verifikasi",
        })
        .await?;
        let _submission = create!(Submission {
            registration_id: reg.id,
            event_id: ev.id,
            category_id: cat.id,
            judul: "Karya 4A",
        })
        .await?;

        let eid = ev.id as i64;
        let cid = cat.id as i64;
        let rid = reg.id as i64;
        let tid = team.id as i64;
        let oid = org.id as i64;

        let bad_reg_status = db::query!(
            "INSERT INTO registrations (event_id, category_id, idempotency_key, nama, email, status, harga_saat_daftar, kedaluwarsa_pada, created_at, updated_at) VALUES ({eid}, {cid}, 'bad-st', 'X', 'x@test.id', 'status_ngasal', 0, NOW(), NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(bad_reg_status.is_err(), "invalid registrations.status must fail CHECK");

        let bad_kode_unik = db::query!(
            "INSERT INTO registrations (event_id, category_id, idempotency_key, nama, email, status, harga_saat_daftar, kode_unik, kedaluwarsa_pada, created_at, updated_at) VALUES ({eid}, {cid}, 'bad-ku', 'X', 'x@test.id', 'menunggu_bayar', 0, 1000, NOW(), NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(bad_kode_unik.is_err(), "kode_unik=1000 must fail CHECK");

        let bad_peran = db::query!(
            "INSERT INTO team_members (team_id, nama, email, whatsapp, peran, urutan, created_at, updated_at) VALUES ({tid}, 'Bad', 'bad@test.id', '08111', 'captain', 1, NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(bad_peran.is_err(), "invalid team_members.peran must fail CHECK");

        let bad_metode = db::query!(
            "INSERT INTO payments (registration_id, berkas_bukti, mime_type, metode, jumlah, status, created_at, updated_at) VALUES ({rid}, 'a.png', 'image/png', 'crypto', 1000, 'menunggu_verifikasi', NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(bad_metode.is_err(), "invalid payments.metode must fail CHECK");

        let bad_pay_status = db::query!(
            "INSERT INTO payments (registration_id, berkas_bukti, mime_type, metode, jumlah, status, created_at, updated_at) VALUES ({rid}, 'a.png', 'image/png', 'transfer_bank', 1000, 'pending_unknown', NOW(), NOW())"
        )
        .statement()
        .await;
        assert!(bad_pay_status.is_err(), "invalid payments.status must fail CHECK");

        // Deleting organization must cascade cleanly across diamond FK graph (registration_answers -> form_fields uses NO ACTION).
        db::query!("DELETE FROM organizations WHERE id = {oid}")
            .delete()
            .await?;

        Ok(())
    })
    .await
}

#[tokio::test]
async fn backup_verify_covers_all_26_tables_with_zero_broken_fks() -> laravel::Result<()> {
    let app = non_tx_app();
    let (org_id, user_id) = app
        .scope(async || {
            let suffix = laravel::str::uuid().simple().to_string();
            let org = create!(Organization {
                nama: "Org Backup 4A",
                slug: format!("org-bkp-4a-{}", &suffix[..8]),
            })
            .await?;
            let user = create!(User {
                name: "Backup User 4A",
                email: format!("bkp4a-{}@example.test", &suffix[..8]),
                password: "hashed-password",
            })
            .await?;
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: format!("bkp4a{}", &suffix[..6]),
                judul: "Backup 4A",
                status: "terbit",
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Cat 4A",
                harga: 50_000,
                kuota: 5,
            })
            .await?;
            let field = create!(FormField {
                event_id: ev.id,
                label: "Pertanyaan 4A",
                jenis: "teks_pendek",
            })
            .await?;
            let participant = create!(Participant {
                event_id: ev.id,
                email: format!("p-{}@example.test", &suffix[..8]),
                nama: "Peserta 4A",
            })
            .await?;
            let reg = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                participant_id: Some(participant.id),
                idempotency_key: format!("idem-{}", &suffix[..8]),
                nomor_pendaftaran: Some(format!("BKP-2027-{}", &suffix[..4])),
                status_token: Some(format!("tok_{}", suffix)),
                nama: "Peserta 4A",
                email: format!("p-{}@example.test", &suffix[..8]),
                status: "menunggu_verifikasi",
                harga_saat_daftar: 50_000,
                kode_unik: 12,
                persetujuan_data: true,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            let team = create!(Team {
                registration_id: reg.id,
                event_id: ev.id,
                nama_tim: "Tim Backup",
                asal_instansi: "Kampus Backup",
            })
            .await?;
            create!(TeamMember {
                team_id: team.id,
                nama: "Peserta 4A",
                email: format!("p-{}@example.test", &suffix[..8]),
                whatsapp: "081234567890",
                peran: "ketua",
                urutan: 0,
            })
            .await?;
            create!(RegistrationAnswer {
                registration_id: reg.id,
                form_field_id: field.id,
                nilai_teks: Some("Jawaban".to_owned()),
            })
            .await?;
            create!(Payment {
                registration_id: reg.id,
                berkas_bukti: "proofs/bkp.png",
                mime_type: "image/png",
                metode: "transfer_bank",
                jumlah: 50_012,
                diperiksa_oleh: Some(user.id),
                status: "menunggu_verifikasi",
            })
            .await?;
            create!(Submission {
                registration_id: reg.id,
                event_id: ev.id,
                category_id: cat.id,
                judul: "Karya Backup",
            })
            .await?;

            let report = verify_logical_backup_restore().await?;
            assert_eq!(report.source_counts.len(), 27);
            assert_eq!(report.source_counts, report.restored_counts);
            assert_eq!(report.broken_fk_count, 0);
            assert!(*report.source_counts.get("participants").unwrap() >= 1);
            assert!(*report.source_counts.get("teams").unwrap() >= 1);
            assert!(*report.source_counts.get("team_members").unwrap() >= 1);
            assert!(*report.source_counts.get("registration_answers").unwrap() >= 1);
            assert!(*report.source_counts.get("submissions").unwrap() >= 1);

            Ok::<_, laravel::Error>((org.id as i64, user.id as i64))
        })
        .await?;

    app.scope(async || {
        db::query!("DELETE FROM organizations WHERE id = {org_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM users WHERE id = {user_id}")
            .delete()
            .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}
