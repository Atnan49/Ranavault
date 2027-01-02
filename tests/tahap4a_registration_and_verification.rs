use std::collections::BTreeMap;
use std::sync::Arc;

use app::actions::events::wib_date;
use app::actions::expirations::release_expired_registrations;
use app::actions::payments::{
    PaymentActionError, approve_registration, cancel_registration, reject_registration,
    submit_payment_proof_by_token,
};
use app::actions::registrations::{
    AnswerFileUpload, FullRegisterError, FullRegistrationInput, TeamMemberInput, reserve_seat_full,
};
use app::models::{Category, Event, FormField, Organization, Payment, Registration, RegistrationAnswer, Team, TeamMember, User};
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use tokio::sync::Barrier;

const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];
const TINY_PDF: &[u8] = b"%PDF-1.4\n1 0 obj <<>> endobj\ntrailer <<>>\n%%EOF\n";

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
            ("DB_MAX_CONNECTIONS", "30"),
            ("INERTIA_SSR", "false"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .create()
}

fn base_individual_input(event_id: u64, category_id: u64, idem: &str) -> FullRegistrationInput {
    FullRegistrationInput {
        event_id,
        category_id,
        idempotency_key: idem.to_owned(),
        nama: "Sekar Ayu".to_owned(),
        email: "sekar@example.test".to_owned(),
        whatsapp: "081234567890".to_owned(),
        asal_instansi: "Universitas Nusantara".to_owned(),
        nama_tim: None,
        members: Vec::new(),
        answers_text: BTreeMap::new(),
        answers_multi: BTreeMap::new(),
        answers_files: BTreeMap::new(),
        persetujuan_data: true,
        di_bawah_umur: false,
        persetujuan_wali: false,
        nama_wali: None,
        ttl_minutes: 24 * 60,
        authenticated_participant_id: None,
    }
}

#[tokio::test]
async fn reserve_seat_full_100_concurrent_requests_for_10_seats_zero_oversell() -> laravel::Result<()>
{
    let app = non_tx_app();
    let suffix = laravel::str::uuid().simple().to_string();
    let (org_id, event_id, category_id) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Conc 4A",
                slug: format!("org-conc-4a-{}", &suffix[..8]),
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: format!("c4a{}", &suffix[..8]),
                judul: "Conc 4A Fest",
                status: "terbit",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Hackathon",
                slug: Some("hackathon".to_owned()),
                jenis: "individu",
                harga: 85_000,
                kuota: 10,
            })
            .await?;
            Ok::<_, laravel::Error>((org.id, ev.id, cat.id))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(100));
    let mut handles = Vec::with_capacity(100);
    for i in 0..100 {
        let app_c = app.clone();
        let barrier_c = Arc::clone(&barrier);
        let sfx = suffix.clone();
        handles.push(tokio::spawn(async move {
            barrier_c.wait().await;
            app_c
                .scope(async || {
                    let mut inp = base_individual_input(
                        event_id,
                        category_id,
                        &format!("conc-{sfx}-{i}"),
                    );
                    inp.email = format!("peserta-{i}@example.test");
                    reserve_seat_full(inp).await
                })
                .await
        }));
    }

    let mut ok_regs = Vec::new();
    let mut quota_full = 0usize;
    for handle in handles {
        let res = handle.await.unwrap();
        match res {
            Ok(r) if r.created => ok_regs.push(r.registration),
            Err(FullRegisterError::QuotaFull) => quota_full += 1,
            other => panic!("unexpected result: {other:?}"),
        }
    }

    assert_eq!(ok_regs.len(), 10);
    assert_eq!(quota_full, 90);

    let mut nomor_set = std::collections::BTreeSet::new();
    for reg in &ok_regs {
        let nomor = reg.nomor_pendaftaran.clone().expect("nomor_pendaftaran required");
        assert!(nomor_set.insert(nomor));
        assert!(reg.status_token.as_deref().is_some_and(|t| t.len() >= 32));
        assert!((1..=999).contains(&reg.kode_unik));
        assert_eq!(reg.status, "menunggu_bayar");
    }

    app.scope(async || {
        let reloaded = Category::find_or_fail(category_id).await?;
        assert_eq!(reloaded.terisi, 10);
        let oid = org_id as i64;
        db::query!("DELETE FROM organizations WHERE id = {oid}")
            .delete()
            .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn reserve_seat_full_validates_team_members_minor_consent_and_8_field_types(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Val 4A",
            slug: "org-val-4a",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "val4a",
            judul: "Val 4A Fest",
            status: "terbit",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
            original_end_date: Some(wib_date(now + (5 * 24).hours())),
        })
        .await?;
        let other_ev = create!(Event {
            organization_id: org.id,
            subdomain: "val4aother",
            judul: "Other Event",
            status: "terbit",
        })
        .await?;
        let other_field = create!(FormField {
            event_id: other_ev.id,
            label: "Injected Field",
            jenis: "teks_pendek",
        })
        .await?;
        let sys_field = create!(FormField {
            event_id: ev.id,
            label: "Nama lengkap",
            jenis: "teks_pendek",
            wajib: true,
            is_system: true,
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Web App",
            slug: Some("web-app".to_owned()),
            jenis: "tim",
            anggota_min: 2,
            anggota_maks: 3,
            harga: 85_000,
            kuota: 1,
        })
        .await?;
        let f_text = create!(FormField {
            event_id: ev.id,
            label: "Sumber info",
            jenis: "pilihan_tunggal",
            wajib: true,
            opsi_json: json!(["Instagram", "Dosen"]),
        })
        .await?;
        let f_multi = create!(FormField {
            event_id: ev.id,
            label: "Minat",
            jenis: "pilihan_ganda",
            wajib: false,
            opsi_json: json!(["AI", "Web"]),
        })
        .await?;
        let f_file = create!(FormField {
            event_id: ev.id,
            label: "KTM PDF",
            jenis: "unggah_berkas",
            wajib: true,
        })
        .await?;

        // 1. Duplicate case-insensitive team email must fail Validation (not DB 500).
        let mut dup_team = base_individual_input(ev.id, cat.id, "val-dup-email");
        dup_team.email = "Ketua@Kampus.ac.id".to_owned();
        dup_team.nama_tim = Some("Tim Dup".to_owned());
        dup_team.members = vec![TeamMemberInput {
            nama: "Anggota 2".to_owned(),
            email: "ketua@kampus.ac.id".to_owned(),
            whatsapp: "081299990001".to_owned(),
        }];
        dup_team.answers_text.insert(f_text.id, "Instagram".to_owned());
        dup_team.answers_files.insert(
            f_file.id,
            AnswerFileUpload {
                original_name: "ktm.pdf".to_owned(),
                bytes: TINY_PDF.to_vec(),
            },
        );
        let res = reserve_seat_full(dup_team).await;
        assert!(matches!(res, Err(FullRegisterError::Validation(_))));

        // 2. Member count below anggota_min (only ketua = 1 < 2).
        let mut too_few = base_individual_input(ev.id, cat.id, "val-few");
        too_few.nama_tim = Some("Tim Kecil".to_owned());
        too_few.answers_text.insert(f_text.id, "Instagram".to_owned());
        too_few.answers_files.insert(
            f_file.id,
            AnswerFileUpload {
                original_name: "ktm.pdf".to_owned(),
                bytes: TINY_PDF.to_vec(),
            },
        );
        assert!(matches!(
            reserve_seat_full(too_few).await,
            Err(FullRegisterError::Validation(_))
        ));

        // 3. Minor without guardian consent.
        let mut minor_bad = base_individual_input(ev.id, cat.id, "val-minor");
        minor_bad.nama_tim = Some("Tim Muda".to_owned());
        minor_bad.di_bawah_umur = true;
        minor_bad.members = vec![TeamMemberInput {
            nama: "Nadia".to_owned(),
            email: "nadia@kampus.ac.id".to_owned(),
            whatsapp: "081299990002".to_owned(),
        }];
        minor_bad.answers_text.insert(f_text.id, "Instagram".to_owned());
        minor_bad.answers_files.insert(
            f_file.id,
            AnswerFileUpload {
                original_name: "ktm.pdf".to_owned(),
                bytes: TINY_PDF.to_vec(),
            },
        );
        assert!(matches!(
            reserve_seat_full(minor_bad).await,
            Err(FullRegisterError::Validation(_))
        ));

        // 4. Spoofed MIME (.jpg containing HTML).
        let mut spoof = base_individual_input(ev.id, cat.id, "val-spoof");
        spoof.nama_tim = Some("Tim Spoof".to_owned());
        spoof.members = vec![TeamMemberInput {
            nama: "Nadia".to_owned(),
            email: "nadia@kampus.ac.id".to_owned(),
            whatsapp: "081299990002".to_owned(),
        }];
        spoof.answers_text.insert(f_text.id, "Instagram".to_owned());
        spoof.answers_files.insert(
            f_file.id,
            AnswerFileUpload {
                original_name: "ktm.jpg".to_owned(),
                bytes: b"<html><script>alert(1)</script></html>".to_vec(),
            },
        );
        assert!(matches!(
            reserve_seat_full(spoof).await,
            Err(FullRegisterError::Validation(_))
        ));

        // 5. Valid submission ignores cross-event/system form_field_id.
        let mut valid = base_individual_input(ev.id, cat.id, "val-ok");
        valid.nama_tim = Some("Tim Raka".to_owned());
        valid.members = vec![TeamMemberInput {
            nama: "Nadia".to_owned(),
            email: "nadia@kampus.ac.id".to_owned(),
            whatsapp: "081299990002".to_owned(),
        }];
        valid.answers_text.insert(f_text.id, "Instagram".to_owned());
        valid.answers_text.insert(other_field.id, "Should be ignored".to_owned());
        valid.answers_text.insert(sys_field.id, "Should be ignored".to_owned());
        valid.answers_multi.insert(f_multi.id, vec!["AI".to_owned(), "Web".to_owned()]);
        valid.answers_files.insert(
            f_file.id,
            AnswerFileUpload {
                original_name: "../../ktm.pdf".to_owned(),
                bytes: TINY_PDF.to_vec(),
            },
        );
        let saved = reserve_seat_full(valid)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert!(saved.created);

        let team = Team::first_where(Team::registration_id.eq(saved.registration.id))
            .await?
            .expect("team row created");
        let members = TeamMember::query()
            .filter(TeamMember::team_id.eq(team.id))
            .order_by(TeamMember::urutan.asc())
            .get()
            .await?;
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].peran, "ketua");
        assert_eq!(members[1].peran, "anggota");

        let answers = RegistrationAnswer::query()
            .filter(RegistrationAnswer::registration_id.eq(saved.registration.id))
            .get()
            .await?;
        assert_eq!(answers.len(), 3);
        assert!(answers.iter().all(|a| a.form_field_id != other_field.id && a.form_field_id != sys_field.id));
        let file_ans = answers.iter().find(|a| a.form_field_id == f_file.id).unwrap();
        let stored_path = file_ans.berkas_path.clone().unwrap();
        assert!(storage::exists(&stored_path).await?);

        // 6. Quota full cleanup: uploading a file when quota is full must NOT leak an orphaned file in storage.
        let before_files = storage::exists(&stored_path).await?;
        assert!(before_files);
        let mut full_inp = base_individual_input(ev.id, cat.id, "val-full");
        full_inp.email = "late@kampus.ac.id".to_owned();
        full_inp.nama_tim = Some("Tim Telat".to_owned());
        full_inp.members = vec![TeamMemberInput {
            nama: "Bima".to_owned(),
            email: "bima@kampus.ac.id".to_owned(),
            whatsapp: "081299990003".to_owned(),
        }];
        full_inp.answers_text.insert(f_text.id, "Dosen".to_owned());
        full_inp.answers_files.insert(
            f_file.id,
            AnswerFileUpload {
                original_name: "telat.pdf".to_owned(),
                bytes: TINY_PDF.to_vec(),
            },
        );
        let mut stream_before = storage::all_files(&format!("reg-files/event-{}", ev.id))?;
        let mut count_before = 0usize;
        while let Some(item) = laravel::stream::StreamExt::next(&mut stream_before).await {
            let _ = item?;
            count_before += 1;
        }
        assert!(matches!(
            reserve_seat_full(full_inp).await,
            Err(FullRegisterError::QuotaFull)
        ));
        let mut stream_after = storage::all_files(&format!("reg-files/event-{}", ev.id))?;
        let mut count_after = 0usize;
        while let Some(item) = laravel::stream::StreamExt::next(&mut stream_after).await {
            let _ = item?;
            count_after += 1;
        }
        assert_eq!(count_before, count_after, "orphan file must be cleaned on QuotaFull");

        let _ = storage::delete(&stored_path).await;
        Ok(())
    })
    .await
}

#[laravel::test]
async fn reserve_seat_full_free_category_marks_lunas_with_zero_kode_unik(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Free 4A",
            slug: "org-free-4a",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "free4a",
            judul: "Free Fest",
            status: "terbit",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
            original_end_date: Some(wib_date(now + (5 * 24).hours())),
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Seminar Gratis",
            harga: 0,
            kuota: 5,
        })
        .await?;

        let res = reserve_seat_full(base_individual_input(ev.id, cat.id, "free-idem-1"))
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(res.registration.status, "lunas");
        assert_eq!(res.registration.kode_unik, 0);

        let pay = Payment::first_where(Payment::registration_id.eq(res.registration.id))
            .await?
            .expect("free payment row created");
        assert_eq!(pay.metode, "gratis");
        assert_eq!(pay.jumlah, 0);
        assert_eq!(pay.status, "disetujui");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn proof_upload_races_cleanly_with_expiration_and_legacy_proofs_store_sets_menunggu_verifikasi(
    app: Application,
) -> laravel::Result<()> {
    let (ev_id, reg_expired_tok, reg_ok_tok, legacy_reg_id, legacy_cat_id) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Exp 4A",
                slug: "org-exp-4a",
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "exp4a",
                judul: "Exp Fest",
                status: "terbit",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Workshop",
                harga: 50_000,
                kuota: 10,
                terisi: 3,
            })
            .await?;
            let r_exp = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "exp-1",
                status_token: Some("tok_expired_123456789012345678901234567890".to_owned()),
                nama: "Exp",
                email: "exp@test.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 50_000,
                kode_unik: 10,
                kedaluwarsa_pada: laravel::now() - 5.minutes(),
            })
            .await?;
            let r_ok = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "ok-1",
                status_token: Some("tok_valid_12345678901234567890123456789012".to_owned()),
                nama: "Ok",
                email: "ok@test.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 50_000,
                kode_unik: 25,
                kedaluwarsa_pada: laravel::now() + 2.hours(),
            })
            .await?;
            let r_leg = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "leg-1",
                nama: "Leg",
                email: "leg@test.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 50_000,
                kedaluwarsa_pada: laravel::now() + 2.hours(),
            })
            .await?;

            // Expired proof must fail with Conflict and leave zero files.
            let exp_res = submit_payment_proof_by_token(
                ev.id,
                r_exp.status_token.as_deref().unwrap(),
                "transfer_bank",
                TINY_PNG,
            )
            .await;
            assert!(matches!(exp_res, Err(PaymentActionError::Conflict(_))));

            // Valid proof transitions to menunggu_verifikasi and survives release_expired_registrations.
            let pay_ok = submit_payment_proof_by_token(
                ev.id,
                r_ok.status_token.as_deref().unwrap(),
                "qris",
                TINY_PNG,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            assert_eq!(pay_ok.metode, "qris");
            assert_eq!(pay_ok.jumlah, 50_025);
            let _ = storage::delete(&pay_ok.berkas_bukti).await;

            release_expired_registrations((laravel::now() + 4.hours()).timestamp()).await?;
            let r_ok_after = Registration::find_or_fail(r_ok.id).await?;
            assert_eq!(r_ok_after.status, "menunggu_verifikasi");
            let r_exp_after = Registration::find_or_fail(r_exp.id).await?;
            assert_eq!(r_exp_after.status, "kedaluwarsa");

            Ok::<_, laravel::Error>((ev.id, r_exp.id, r_ok.id, r_leg.id, cat.id))
        })
        .await?;

    // Verify legacy API POST /daftar/{category_id} + proofs::store sets status='menunggu_verifikasi' and payments.jumlah.
    let reg_res = app
        .post(&format!("/daftar/{legacy_cat_id}"))
        .header("host", "exp4a.ranavault.test")
        .json(json!({
            "idempotency_key": "leg-api-1",
            "nama": "Legacy API",
            "email": "legapi@test.id"
        }))
        .await;
    reg_res.assert_created();
    let reg_body: serde_json::Value = serde_json::from_str(&reg_res.text()).unwrap();
    let api_reg_id = reg_body["registration"]["id"].as_u64().unwrap();
    let signed = reg_body["upload_url"].as_str().unwrap().to_owned();
    let path_q = signed
        .strip_prefix("http://exp4a.ranavault.test:8000")
        .or_else(|| signed.strip_prefix("http://exp4a.ranavault.test"))
        .unwrap_or(&signed);
    let resp = app
        .post(path_q)
        .header("host", "exp4a.ranavault.test")
        .header("content-type", "image/png")
        .body(TINY_PNG.to_vec())
        .await;
    resp.assert_ok();
    app.scope(async || {
        let leg_after = Registration::find_or_fail(api_reg_id).await?;
        assert_eq!(leg_after.status, "menunggu_verifikasi");
        let pay_leg = Payment::first_where(Payment::registration_id.eq(api_reg_id))
            .await?
            .expect("legacy payment row");
        assert_eq!(pay_leg.jumlah, 50_000);
        let _ = storage::delete(&pay_leg.berkas_bukti).await;
        let _ = (ev_id, reg_expired_tok, reg_ok_tok, legacy_reg_id);
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[tokio::test]
async fn concurrent_approve_and_reject_transitions_once_and_releases_quota_at_most_once()
-> laravel::Result<()> {
    let app = non_tx_app();
    let suffix = laravel::str::uuid().simple().to_string();
    let (org_id, user_id, ev_id, cat_id, reg1_id, reg2_id) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Race 4A",
                slug: format!("org-race-4a-{}", &suffix[..8]),
            })
            .await?;
            let user = create!(User {
                name: "Verif 4A",
                email: format!("verif-{}@example.test", &suffix[..8]),
                password: "hash",
            })
            .await?;
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: format!("r4a{}", &suffix[..8]),
                judul: "Race Fest",
                status: "terbit",
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Race Cat",
                harga: 50_000,
                kuota: 10,
                terisi: 2,
            })
            .await?;
            let r1 = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "r1",
                nama: "R1",
                email: "r1@test.id",
                status: "menunggu_verifikasi",
                harga_saat_daftar: 50_000,
                bukti_diunggah_pada: Some(laravel::now()),
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            create!(Payment {
                registration_id: r1.id,
                berkas_bukti: "proofs/r1.png",
                mime_type: "image/png",
                metode: "transfer_bank",
                jumlah: 50_000,
                status: "menunggu_verifikasi",
            })
            .await?;
            let r2 = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "r2",
                nama: "R2",
                email: "r2@test.id",
                status: "menunggu_verifikasi",
                harga_saat_daftar: 50_000,
                bukti_diunggah_pada: Some(laravel::now()),
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            create!(Payment {
                registration_id: r2.id,
                berkas_bukti: "proofs/r2.png",
                mime_type: "image/png",
                metode: "transfer_bank",
                jumlah: 50_000,
                status: "menunggu_verifikasi",
            })
            .await?;
            Ok::<_, laravel::Error>((org.id, user.id, ev.id, cat.id, r1.id, r2.id))
        })
        .await?;

    // Simultaneous approve vs reject on reg1.
    let b1 = Arc::new(Barrier::new(2));
    let (a_app, b_app) = (app.clone(), app.clone());
    let (b1a, b1b) = (Arc::clone(&b1), Arc::clone(&b1));
    let h1 = tokio::spawn(async move {
        b1a.wait().await;
        a_app.scope(async || approve_registration(org_id, ev_id, reg1_id, user_id).await).await
    });
    let h2 = tokio::spawn(async move {
        b1b.wait().await;
        b_app
            .scope(async || reject_registration(org_id, ev_id, reg1_id, user_id, "Nominal kurang jelas").await)
            .await
    });
    let (res1, res2) = (h1.await.unwrap(), h2.await.unwrap());
    let ok_count = usize::from(res1.is_ok()) + usize::from(res2.is_ok());
    let conflict_count = usize::from(matches!(res1, Err(PaymentActionError::Conflict(_))))
        + usize::from(matches!(res2, Err(PaymentActionError::Conflict(_))));
    assert_eq!(ok_count, 1);
    assert_eq!(conflict_count, 1);

    // Double reject on reg2 must decrement quota exactly once.
    let b2 = Arc::new(Barrier::new(2));
    let (c_app, d_app) = (app.clone(), app.clone());
    let (b2a, b2b) = (Arc::clone(&b2), Arc::clone(&b2));
    let h3 = tokio::spawn(async move {
        b2a.wait().await;
        c_app
            .scope(async || reject_registration(org_id, ev_id, reg2_id, user_id, "Foto buram sekali").await)
            .await
    });
    let h4 = tokio::spawn(async move {
        b2b.wait().await;
        d_app
            .scope(async || reject_registration(org_id, ev_id, reg2_id, user_id, "Nominal tidak cocok").await)
            .await
    });
    let (res3, res4) = (h3.await.unwrap(), h4.await.unwrap());
    assert_eq!(usize::from(res3.is_ok()) + usize::from(res4.is_ok()), 1);
    assert_eq!(
        usize::from(matches!(res3, Err(PaymentActionError::Conflict(_))))
            + usize::from(matches!(res4, Err(PaymentActionError::Conflict(_)))),
        1
    );

    app.scope(async || {
        let cat = Category::find_or_fail(cat_id).await?;
        let r1 = Registration::find_or_fail(reg1_id).await?;
        let expected_terisi = if r1.status == "lunas" { 1 } else { 0 };
        assert_eq!(cat.terisi, expected_terisi);

        let oid = org_id as i64;
        let uid = user_id as i64;
        db::query!("DELETE FROM organizations WHERE id = {oid}").delete().await?;
        db::query!("DELETE FROM users WHERE id = {uid}").delete().await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn lifecycle_selesai_allows_pending_verification_while_diblokir_blocks_all(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org LC 4A",
            slug: "org-lc-4a",
        })
        .await?;
        let user = create!(User {
            name: "LC Reviewer",
            email: "lcrev@example.test",
            password: "hash",
        })
        .await?;
        let ev_done = create!(Event {
            organization_id: org.id,
            subdomain: "done4a",
            judul: "Done Fest",
            status: "selesai",
        })
        .await?;
        let cat_done = create!(Category {
            event_id: ev_done.id,
            nama: "Done Cat",
            harga: 25_000,
            kuota: 5,
            terisi: 2,
        })
        .await?;
        let r_done = create!(Registration {
            event_id: ev_done.id,
            category_id: cat_done.id,
            idempotency_key: "done-1",
            nama: "Done Reg",
            email: "done@test.id",
            status: "menunggu_verifikasi",
            harga_saat_daftar: 25_000,
            bukti_diunggah_pada: Some(laravel::now()),
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        create!(Payment {
            registration_id: r_done.id,
            berkas_bukti: "proofs/d.png",
            mime_type: "image/png",
            status: "menunggu_verifikasi",
            jumlah: 25_000,
        })
        .await?;
        let r_cancel = create!(Registration {
            event_id: ev_done.id,
            category_id: cat_done.id,
            idempotency_key: "cancel-1",
            nama: "Cancel Reg",
            email: "cancel@test.id",
            status: "menunggu_bayar",
            harga_saat_daftar: 25_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;

        let approved = approve_registration(org.id, ev_done.id, r_done.id, user.id)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(approved.status, "lunas");

        let cancelled = cancel_registration(org.id, ev_done.id, r_cancel.id, user.id)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(cancelled.status, "dibatalkan");

        let ev_blk = create!(Event {
            organization_id: org.id,
            subdomain: "blk4a",
            judul: "Blocked Fest",
            status: "diblokir",
        })
        .await?;
        let cat_blk = create!(Category {
            event_id: ev_blk.id,
            nama: "Blk Cat",
            harga: 25_000,
            kuota: 5,
            terisi: 1,
        })
        .await?;
        let r_blk = create!(Registration {
            event_id: ev_blk.id,
            category_id: cat_blk.id,
            idempotency_key: "blk-1",
            nama: "Blk Reg",
            email: "blk@test.id",
            status: "menunggu_verifikasi",
            harga_saat_daftar: 25_000,
            bukti_diunggah_pada: Some(laravel::now()),
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        assert!(matches!(
            approve_registration(org.id, ev_blk.id, r_blk.id, user.id).await,
            Err(PaymentActionError::Conflict(_))
        ));
        assert!(matches!(
            reject_registration(org.id, ev_blk.id, r_blk.id, user.id, "Alasan valid disini").await,
            Err(PaymentActionError::Conflict(_))
        ));
        assert!(matches!(
            cancel_registration(org.id, ev_blk.id, r_blk.id, user.id).await,
            Err(PaymentActionError::Conflict(_))
        ));
        Ok(())
    })
    .await
}

#[laravel::test]
async fn reserve_seat_full_rejects_nan_inf_invalid_date_unknown_multi_and_deduplicates_multi(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Val Minor",
            slug: "org-val-minor-4a",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "valmin4a",
            judul: "Val Minor Fest",
            status: "terbit",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
            original_end_date: Some(wib_date(now + (5 * 24).hours())),
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Umum",
            slug: Some("umum".to_owned()),
            jenis: "individu",
            harga: 0,
            kuota: 10,
        })
        .await?;
        let f_num = create!(FormField {
            event_id: ev.id,
            label: "Usia",
            jenis: "angka",
            wajib: false,
        })
        .await?;
        let f_date = create!(FormField {
            event_id: ev.id,
            label: "Tanggal lahir",
            jenis: "tanggal",
            wajib: false,
        })
        .await?;
        let f_multi = create!(FormField {
            event_id: ev.id,
            label: "Minat",
            jenis: "pilihan_ganda",
            wajib: false,
            opsi_json: json!(["AI", "Web", "Data"]),
        })
        .await?;

        // NaN and inf rejected for angka.
        for bad_num in ["NaN", "inf"] {
            let mut inp = base_individual_input(ev.id, cat.id, &format!("minor-num-{bad_num}"));
            inp.answers_text.insert(f_num.id, bad_num.to_owned());
            let err = reserve_seat_full(inp).await;
            assert!(
                matches!(err, Err(FullRegisterError::Validation(ref m)) if m.contains_key(&format!("answers.{}", f_num.id))),
                "expected validation error for angka={bad_num}, got {err:?}"
            );
        }

        // Invalid calendar dates rejected for tanggal.
        for bad_date in ["2027-02-30", "not-a-date"] {
            let mut inp = base_individual_input(ev.id, cat.id, &format!("minor-date-{bad_date}"));
            inp.answers_text.insert(f_date.id, bad_date.to_owned());
            let err = reserve_seat_full(inp).await;
            assert!(
                matches!(err, Err(FullRegisterError::Validation(ref m)) if m.contains_key(&format!("answers.{}", f_date.id))),
                "expected validation error for tanggal={bad_date}, got {err:?}"
            );
        }

        // Unknown pilihan_ganda option rejected.
        let mut bad_multi = base_individual_input(ev.id, cat.id, "minor-multi-bad");
        bad_multi
            .answers_multi
            .insert(f_multi.id, vec!["InvalidOpt".to_owned()]);
        let err = reserve_seat_full(bad_multi).await;
        assert!(
            matches!(err, Err(FullRegisterError::Validation(ref m)) if m.contains_key(&format!("answers.{}", f_multi.id))),
            "expected validation error for unknown pilihan_ganda option, got {err:?}"
        );

        // Valid date + duplicate pilihan_ganda options succeed and deduplicate preserving order.
        let mut ok = base_individual_input(ev.id, cat.id, "minor-ok");
        ok.answers_text.insert(f_date.id, "2027-05-15".to_owned());
        ok.answers_text.insert(f_num.id, "21".to_owned());
        ok.answers_multi
            .insert(f_multi.id, vec!["AI".to_owned(), "AI".to_owned(), "Web".to_owned()]);
        let saved = reserve_seat_full(ok)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        let ans = RegistrationAnswer::first_where(
            RegistrationAnswer::registration_id.eq(saved.registration.id)
                & RegistrationAnswer::form_field_id.eq(f_multi.id),
        )
        .await?
        .expect("multi answer stored");
        assert_eq!(ans.nilai_json, Some(json!(["AI", "Web"])));

        Ok(())
    })
    .await
}
