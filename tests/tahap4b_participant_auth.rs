use std::collections::BTreeMap;

use app::actions::announcements::{
    count_announcement_recipients_for_akses, list_announcement_recipient_emails_for_akses,
};
use app::actions::events::wib_date;
use app::actions::participant_auth::{
    ParticipantAuthError, SignupOutcome, activate_by_status_token, consume_token_and_set_password,
    hash_participant_token, login_participant, request_password_reset_or_activation,
    signup_participant,
};
use app::actions::registrations::{FullRegistrationInput, reserve_seat_full};
use app::jobs::{SendParticipantAuthEmail, SendRegistrationConfirmation};
use app::models::{Category, Event, Organization, Participant, ParticipantToken, Registration};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn base_reg_input(event_id: u64, category_id: u64, idem: &str, email: &str) -> FullRegistrationInput {
    FullRegistrationInput {
        event_id,
        category_id,
        idempotency_key: idem.to_owned(),
        nama: "Peserta Uji".to_owned(),
        email: email.to_owned(),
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

#[laravel::test]
async fn daftar_akun_creates_new_participant_and_logs_in(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Auth 4B",
            slug: "org-auth-4b-1",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "auth4b1",
            judul: "Auth Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
        })
        .await?;

        let out = signup_participant(
            ev.id,
            "Raka Pratama",
            "Raka@Kampus.ac.id",
            Some("081234567890"),
            Some("Universitas Nusantara"),
            "Rahasia123",
            "Rahasia123",
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        let pt = match out {
            SignupOutcome::Created(p) => p,
            SignupOutcome::NeutralNotice => panic!("expected Created"),
        };
        assert_eq!(pt.email, "raka@kampus.ac.id");
        assert!(pt.password_hash.is_some());

        let ok = login_participant(ev.id, "raka@kampus.ac.id", "Rahasia123")
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(ok.id, pt.id);

        let bad = login_participant(ev.id, "raka@kampus.ac.id", "SalahBanget").await;
        assert!(matches!(bad, Err(ParticipantAuthError::InvalidCredentials)));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn daftar_akun_never_overwrites_null_password_and_anon_register_never_attaches_to_protected_account(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let fake_mail = mail::fake();
        let org = create!(Organization {
            nama: "Org Takeover 4B",
            slug: "org-takeover-4b",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "takeover4b",
            judul: "Takeover Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
            original_end_date: Some(wib_date(now + (5 * 24).hours())),
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Tiket Gratis",
            slug: Some("tiket-gratis".to_owned()),
            jenis: "individu",
            harga: 0,
            kuota: 10,
        })
        .await?;

        // 4A participant row with password_hash = NULL.
        let pt_null = create!(Participant {
            event_id: ev.id,
            email: "legacy4a@kampus.ac.id",
            nama: "Peserta 4A",
        })
        .await?;

        let out = signup_participant(
            ev.id,
            "Penyerang",
            "legacy4a@kampus.ac.id",
            None,
            None,
            "Hijack1234",
            "Hijack1234",
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert!(matches!(out, SignupOutcome::NeutralNotice));

        let reloaded = Participant::find_or_fail(pt_null.id).await?;
        assert!(
            reloaded.password_hash.is_none(),
            "signup must never overwrite existing NULL password_hash"
        );
        let tok = ParticipantToken::first_where(
            ParticipantToken::participant_id.eq(pt_null.id) & ParticipantToken::jenis.eq("aktivasi"),
        )
        .await?
        .expect("activation token must be created");
        assert_eq!(tok.token_hash.len(), 64);

        // Protected participant account.
        let created = signup_participant(
            ev.id,
            "Korban",
            "korban@kampus.ac.id",
            Some("081200001111"),
            Some("ITB"),
            "AmanBanget123",
            "AmanBanget123",
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert!(matches!(created, SignupOutcome::Created(_)));

        // Repeated signup returns same NeutralNotice.
        let dup = signup_participant(
            ev.id,
            "Korban 2",
            "korban@kampus.ac.id",
            None,
            None,
            "BaruBanget123",
            "BaruBanget123",
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert!(matches!(dup, SignupOutcome::NeutralNotice));

        // Anonymous registration using protected email must leave participant_id = NULL.
        let reg_res = reserve_seat_full(base_reg_input(
            ev.id,
            cat.id,
            "anon-pollute-1",
            "korban@kampus.ac.id",
        ))
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(
            reg_res.registration.participant_id, None,
            "anonymous registration must not attach to password-protected participant"
        );

        let _ = fake_mail;
        Ok(())
    })
    .await
}

#[laravel::test]
async fn activate_by_status_token_and_single_use_reset_token(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Act 4B",
            slug: "org-act-4b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "act4b",
            judul: "Act Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Web",
            slug: Some("web".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 5,
        })
        .await?;
        let pt = create!(Participant {
            event_id: ev.id,
            email: "sekar@kampus.ac.id",
            nama: "Sekar",
        })
        .await?;
        let status_tok = "tok_activate_4b_1234567890123456789012345";
        create!(Registration {
            event_id: ev.id,
            category_id: cat.id,
            participant_id: Some(pt.id),
            idempotency_key: "act-reg-1",
            status_token: Some(status_tok.to_owned()),
            nama: "Sekar",
            email: "sekar@kampus.ac.id",
            status: "menunggu_bayar",
            harga_saat_daftar: 50_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;

        let activated = activate_by_status_token(ev.id, status_tok, "SandiKuat9", "SandiKuat9")
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert!(activated.email_terverifikasi_pada.is_some());
        assert!(activated.password_hash.is_some());

        // Second activation attempt must fail with Conflict.
        let again = activate_by_status_token(ev.id, status_tok, "SandiLain9", "SandiLain9").await;
        assert!(matches!(again, Err(ParticipantAuthError::Conflict(_))));

        // Single-use reset token.
        let raw_tok = "raw_reset_token_4b_abcdefghij1234567890";
        let hash = hash_participant_token(raw_tok);
        create!(ParticipantToken {
            event_id: ev.id,
            participant_id: pt.id,
            jenis: "reset_sandi",
            token_hash: hash,
            kedaluwarsa_pada: laravel::now() + 1.hours(),
        })
        .await?;

        let reset_ok = consume_token_and_set_password(ev.id, raw_tok, "ResetBaru99", "ResetBaru99")
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(reset_ok.id, pt.id);

        let reuse = consume_token_and_set_password(ev.id, raw_tok, "ResetDua99", "ResetDua99").await;
        assert!(matches!(reuse, Err(ParticipantAuthError::InvalidToken)));

        // Login works with new password.
        let _ = login_participant(ev.id, "sekar@kampus.ac.id", "ResetBaru99")
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        // Request reset returns Ok even for unknown email (anti-enumeration).
        request_password_reset_or_activation(ev.id, "tidakada@kampus.ac.id")
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        Ok(())
    })
    .await
}

#[laravel::test]
async fn announcement_emails_for_peserta_only_target_lunas(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Ann 4B",
            slug: "org-ann-4b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "ann4b",
            judul: "Ann 4B Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "CTF",
            harga: 50_000,
            kuota: 10,
        })
        .await?;
        for (idx, (em, st)) in [
            ("lunas@test.id", "lunas"),
            ("bayar@test.id", "menunggu_bayar"),
            ("verif@test.id", "menunggu_verifikasi"),
            ("tolak@test.id", "ditolak"),
        ]
        .iter()
        .enumerate()
        {
            create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: format!("ann4b-{idx}"),
                nama: "P",
                email: *em,
                status: *st,
                harga_saat_daftar: 50_000,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
        }

        assert_eq!(count_announcement_recipients_for_akses(ev.id, "umum").await?, 3);
        assert_eq!(count_announcement_recipients_for_akses(ev.id, "peserta").await?, 1);
        let peserta_emails = list_announcement_recipient_emails_for_akses(ev.id, "peserta").await?;
        assert_eq!(peserta_emails, vec!["lunas@test.id".to_owned()]);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn send_participant_auth_email_and_confirmation_note_work(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Mail 4B",
            slug: "org-mail-4b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "mail4b",
            judul: "Mail 4B Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Web",
            harga: 50_000,
            kuota: 5,
        })
        .await?;
        let reg = create!(Registration {
            event_id: ev.id,
            category_id: cat.id,
            idempotency_key: "mail4b-1",
            status_token: Some("tok_mail4b_1234567890123456789012345678".to_owned()),
            nama: "Bima",
            email: "bima@test.id",
            status: "menunggu_bayar",
            harga_saat_daftar: 50_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;

        SendParticipantAuthEmail {
            event_id: ev.id,
            email: "bima@test.id".to_owned(),
            nama: "Bima".to_owned(),
            token: "tok_raw_auth_1234567890".to_owned(),
            jenis: "aktivasi".to_owned(),
        }
        .handle()
        .await?;

        SendRegistrationConfirmation {
            registration_id: reg.id,
        }
        .handle()
        .await?;

        Ok(())
    })
    .await
}
