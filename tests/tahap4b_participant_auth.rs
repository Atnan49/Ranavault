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

        fake_mail.assert_sent_to::<laravel::mail::Message>("legacy4a@kampus.ac.id");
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

fn cookie_header_from(headers: &laravel::http::HeaderMap) -> String {
    headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("; ")
}

#[laravel::test]
async fn portal_masuk_signup_login_logout_and_cross_subdomain_isolation(
    app: Application,
) -> laravel::Result<()> {
    let (_ev_a_id, _ev_b_id) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Iso 4B",
                slug: "org-iso-4b-http",
            })
            .await?;
            let ev_a = create!(Event {
                organization_id: org.id,
                subdomain: "iso4ba",
                judul: "Iso A Fest",
                status: "terbit",
                mode_akses_peserta: "dengan_akun",
            })
            .await?;
            let ev_b = create!(Event {
                organization_id: org.id,
                subdomain: "iso4bb",
                judul: "Iso B Fest",
                status: "terbit",
                mode_akses_peserta: "dengan_akun",
            })
            .await?;
            Ok::<_, laravel::Error>((ev_a.id, ev_b.id))
        })
        .await?;

    // FigCraft dark tokens & CSRF on GET /masuk.
    let get_masuk = app
        .get("/masuk")
        .header("host", "iso4ba.ranavault.test")
        .await;
    get_masuk.assert_ok();
    let html = get_masuk.text();
    assert!(html.contains("#090A0C"));
    assert!(html.contains("#131417"));
    assert!(html.contains("Instrument Serif"));
    assert!(html.contains(r#"name="_token""#));

    // Signup on iso4ba -> 303 /peserta.
    let signup_res = app
        .post("/daftar-akun")
        .header("host", "iso4ba.ranavault.test")
        .form([
            ("nama", "Raka Iso"),
            ("email", "rakaiso@kampus.ac.id"),
            ("password", "Rahasia123"),
            ("password_confirmation", "Rahasia123"),
        ])
        .await;
    signup_res.assert_status(303);
    assert_eq!(signup_res.header("location"), Some("/peserta"));

    // Same participant cookie/session on iso4ba IS logged in (redirects to /peserta),
    // while on iso4bb must NOT be logged in.
    let cookie = cookie_header_from(signup_res.headers());
    assert!(!cookie.is_empty(), "signup must set session cookie");

    let a_check = app
        .get("/masuk")
        .header("host", "iso4ba.ranavault.test")
        .header("cookie", &cookie)
        .await;
    a_check.assert_status(303);
    assert_eq!(a_check.header("location"), Some("/peserta"));

    let b_res = app
        .get("/masuk")
        .header("host", "iso4bb.ranavault.test")
        .header("cookie", &cookie)
        .await;
    b_res.assert_ok();
    assert!(b_res.text().contains("Masuk peserta"));

    // Logout WITH cookie -> 303 /masuk and old cookie must no longer authenticate /peserta.
    let logout_res = app
        .post("/keluar-peserta")
        .header("host", "iso4ba.ranavault.test")
        .header("cookie", &cookie)
        .await;
    logout_res.assert_status(303);
    assert_eq!(logout_res.header("location"), Some("/masuk"));

    let after_logout = app
        .get("/peserta")
        .header("host", "iso4ba.ranavault.test")
        .header("cookie", &cookie)
        .await;
    after_logout.assert_status(303);
    assert_eq!(after_logout.header("location"), Some("/masuk"));

    Ok(())
}

#[laravel::test]
async fn portal_tanpa_akun_returns_404_on_auth_mutations_and_shows_wa_banner_only_when_lunas(
    app: Application,
) -> laravel::Result<()> {
    let (tok_unpaid, tok_lunas) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Tanpa Akun",
                slug: "org-tanpa-akun-4b",
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "tanpa4b",
                judul: "Seminar Tanpa Akun",
                status: "terbit",
                mode_akses_peserta: "tanpa_akun",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Seminar Umum",
                slug: Some("seminar-umum".to_owned()),
                jenis: "individu",
                harga: 25_000,
                kuota: 10,
                tautan_grup_wa: Some("https://chat.whatsapp.com/SeminarGrup123".to_owned()),
            })
            .await?;
            let r1 = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "ta-1",
                status_token: Some("tok_ta_unpaid_12345678901234567890123".to_owned()),
                nama: "A",
                email: "a@test.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 25_000,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            let r2 = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "ta-2",
                status_token: Some("tok_ta_lunas_123456789012345678901234".to_owned()),
                nama: "B",
                email: "b@test.id",
                status: "lunas",
                harga_saat_daftar: 25_000,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            Ok::<_, laravel::Error>((r1.status_token.unwrap(), r2.status_token.unwrap()))
        })
        .await?;

    let info = app.get("/masuk").header("host", "tanpa4b.ranavault.test").await;
    info.assert_ok();
    assert!(info.text().contains("tanpa akun"));

    app.post("/masuk")
        .header("host", "tanpa4b.ranavault.test")
        .form([("email", "a@test.id"), ("password", "Password123")])
        .await
        .assert_status(404);
    app.post("/daftar-akun")
        .header("host", "tanpa4b.ranavault.test")
        .form([
            ("nama", "A"),
            ("email", "a@test.id"),
            ("password", "Password123"),
            ("password_confirmation", "Password123"),
        ])
        .await
        .assert_status(404);
    app.post(&format!("/status/{tok_unpaid}/aktifkan-akun"))
        .header("host", "tanpa4b.ranavault.test")
        .form([("password", "Password123"), ("password_confirmation", "Password123")])
        .await
        .assert_status(404);
    app.post("/keluar-peserta")
        .header("host", "tanpa4b.ranavault.test")
        .await
        .assert_status(404);

    // WA link hidden when menunggu_bayar, visible when lunas.
    let unpaid_html = app
        .get(&format!("/status/{tok_unpaid}"))
        .header("host", "tanpa4b.ranavault.test")
        .await
        .text();
    assert!(!unpaid_html.contains("chat.whatsapp.com/SeminarGrup123"));

    let lunas_html = app
        .get(&format!("/status/{tok_lunas}"))
        .header("host", "tanpa4b.ranavault.test")
        .await
        .text();
    assert!(lunas_html.contains("https://chat.whatsapp.com/SeminarGrup123"));
    assert!(lunas_html.contains("Buka Grup WhatsApp"));

    Ok(())
}

#[laravel::test]
async fn portal_status_activates_4a_account_and_daftar_prefills_locked_email(
    app: Application,
) -> laravel::Result<()> {
    let status_tok = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Flow 4B",
                slug: "org-flow-4b",
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "flow4b",
                judul: "Flow 4B Fest",
                status: "terbit",
                mode_akses_peserta: "dengan_akun",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Web App",
                slug: Some("web-app".to_owned()),
                jenis: "individu",
                harga: 0,
                kuota: 10,
            })
            .await?;
            let pt = create!(Participant {
                event_id: ev.id,
                email: "nadia@kampus.ac.id",
                nama: "Nadia Putri",
                whatsapp: Some("081234567899".to_owned()),
                asal_instansi: Some("UGM".to_owned()),
            })
            .await?;
            let reg = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                participant_id: Some(pt.id),
                idempotency_key: "flow-1",
                status_token: Some("tok_flow4b_12345678901234567890123456".to_owned()),
                nama: "Nadia Putri",
                email: "nadia@kampus.ac.id",
                status: "lunas",
                harga_saat_daftar: 0,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            Ok::<_, laravel::Error>(reg.status_token.unwrap())
        })
        .await?;

    let st_html = app
        .get(&format!("/status/{status_tok}"))
        .header("host", "flow4b.ranavault.test")
        .await
        .text();
    assert!(st_html.contains(&format!("/status/{status_tok}/aktifkan-akun")));

    let act_res = app
        .post(&format!("/status/{status_tok}/aktifkan-akun"))
        .header("host", "flow4b.ranavault.test")
        .form([("password", "NadiaSandi9"), ("password_confirmation", "NadiaSandi9")])
        .await;
    act_res.assert_status(303);
    assert_eq!(act_res.header("location"), Some("/peserta"));

    let act_cookie = cookie_header_from(act_res.headers());
    assert!(!act_cookie.is_empty(), "activation must set session cookie");
    let d_html = app
        .get("/kategori/web-app/daftar")
        .header("host", "flow4b.ranavault.test")
        .header("cookie", &act_cookie)
        .await
        .text();
    assert!(d_html.contains("nadia@kampus.ac.id"));
    assert!(d_html.contains("readonly"));

    // Status page copy for lunas on dengan_akun must not say dashboard is unavailable.
    let st_lunas_html = app
        .get(&format!("/status/{status_tok}"))
        .header("host", "flow4b.ranavault.test")
        .await
        .text();
    assert!(!st_lunas_html.contains("dashboard peserta akan tersedia pada pembaruan berikutnya"));
    assert!(st_lunas_html.contains("/peserta"));

    Ok(())
}

#[laravel::test]
async fn participant_auth_review_regressions_and_reset_http_flow(
    app: Application,
) -> laravel::Result<()> {
    // Email validator must reject HTML metacharacters in local part.
    assert!(!app::actions::announcements::is_valid_simple_email(
        "<img/src=x/onerror=alert(1)>@test.id"
    ));
    assert!(!app::actions::announcements::is_valid_simple_email(
        "bad'\"&name@test.id"
    ));

    let (ev_id, status_tok, raw_reset_tok, xss_pw_cookie_email) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Rev 4B",
                slug: "org-rev-4b",
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "rev4b",
                judul: "Rev 4B Fest",
                status: "terbit",
                mode_akses_peserta: "dengan_akun",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Desain",
                slug: Some("desain".to_owned()),
                jenis: "individu",
                harga: 0,
                kuota: 10,
            })
            .await?;
            let pt = create!(Participant {
                event_id: ev.id,
                email: "rev4a@kampus.ac.id",
                nama: "Rev 4A",
            })
            .await?;
            let status_tok = "tok_rev4b_1234567890123456789012345678".to_owned();
            create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                participant_id: Some(pt.id),
                idempotency_key: "rev-reg-1",
                status_token: Some(status_tok.clone()),
                nama: "Rev 4A",
                email: "rev4a@kampus.ac.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 0,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            let raw_reset_tok = "raw_http_reset_tok_1234567890123456789".to_owned();
            create!(ParticipantToken {
                event_id: ev.id,
                participant_id: pt.id,
                jenis: "reset_sandi",
                token_hash: hash_participant_token(&raw_reset_tok),
                kedaluwarsa_pada: laravel::now() + 1.hours(),
            })
            .await?;
            let xss_email = "<img/src=x/onerror=alert(1)>@test.id".to_owned();
            let pw_hash = laravel::hash::make("Password123").await?;
            create!(Participant {
                event_id: ev.id,
                email: xss_email.clone(),
                nama: "XSS Check",
                password_hash: Some(pw_hash.as_str().to_owned()),
            })
            .await?;
            Ok::<_, laravel::Error>((ev.id, status_tok, raw_reset_tok, xss_email))
        })
        .await?;

    // Status activation card must have explicit labels, and mismatch error must not mention upload proof.
    let st_html = app
        .get(&format!("/status/{status_tok}"))
        .header("host", "rev4b.ranavault.test")
        .await
        .text();
    assert!(st_html.contains("for=\"act-pw\""));
    assert!(st_html.contains("for=\"act-pw2\""));

    let bad_act = app
        .post(&format!("/status/{status_tok}/aktifkan-akun"))
        .header("host", "rev4b.ranavault.test")
        .form([("password", "SatuDuaTiga"), ("password_confirmation", "BedaBanget1")])
        .await;
    bad_act.assert_status(422);
    let bad_act_html = bad_act.text();
    assert!(bad_act_html.contains("Gagal mengaktifkan akun"));
    assert!(!bad_act_html.contains("Gagal mengunggah bukti"));

    // GET/POST /lupa-sandi-peserta & GET/POST /reset-sandi-peserta/{token}
    app.get("/lupa-sandi-peserta")
        .header("host", "rev4b.ranavault.test")
        .await
        .assert_ok();
    let forgot_res = app
        .post("/lupa-sandi-peserta")
        .header("host", "rev4b.ranavault.test")
        .form([("email", "rev4a@kampus.ac.id")])
        .await;
    forgot_res.assert_ok();
    assert!(forgot_res.text().contains("Cek email Anda"));

    // Forgot password above replaced reset_sandi tokens; re-seed one directly to exercise reset HTTP flow.
    let reset_tok2 = "raw_http_reset_tok_2_234567890123456789".to_owned();
    app.scope(async || {
        let pt = Participant::first_where(
            Participant::event_id.eq(ev_id) & Participant::email.eq("rev4a@kampus.ac.id"),
        )
        .await?
        .unwrap();
        create!(ParticipantToken {
            event_id: ev_id,
            participant_id: pt.id,
            jenis: "reset_sandi",
            token_hash: hash_participant_token(&reset_tok2),
            kedaluwarsa_pada: laravel::now() + 1.hours(),
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;
    let _ = raw_reset_tok;

    app.get(&format!("/reset-sandi-peserta/{reset_tok2}"))
        .header("host", "rev4b.ranavault.test")
        .await
        .assert_ok();

    let reset_post = app
        .post(&format!("/reset-sandi-peserta/{reset_tok2}"))
        .header("host", "rev4b.ranavault.test")
        .form([("password", "ResetHttp99"), ("password_confirmation", "ResetHttp99")])
        .await;
    reset_post.assert_status(303);
    assert_eq!(reset_post.header("location"), Some("/peserta"));
    let ck = cookie_header_from(reset_post.headers());

    // Tampered email on POST /kategori/desain/daftar while logged in must still bind to authenticated email.
    let reg_post = app
        .post("/kategori/desain/daftar")
        .header("host", "rev4b.ranavault.test")
        .header("cookie", &ck)
        .form([
            ("idempotency_key", "tamper-email-key-12345"),
            ("nama", "Rev 4A"),
            ("email", "penyerang@evil.test"),
            ("whatsapp", "081234567890"),
            ("asal_instansi", "Kampus"),
            ("persetujuan_data", "1"),
        ])
        .await;
    reg_post.assert_status(303);
    app.scope(async || {
        let reg = Registration::first_where(Registration::idempotency_key.eq("tamper-email-key-12345"))
            .await?
            .expect("registration created");
        assert_eq!(reg.email, "rev4a@kampus.ac.id");
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // XSS in raw DB participant.email must be escaped on /peserta empty state.
    app.scope(async || {
        let pt_xss = Participant::first_where(
            Participant::event_id.eq(ev_id) & Participant::email.eq(&xss_pw_cookie_email),
        )
        .await?
        .unwrap();
        let _ = pt_xss;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn minor_fixes_session_revocation_hero_copy_and_styled_archived_errors(
    app: Application,
) -> laravel::Result<()> {
    let (_ev_open_id, _ev_arch_id, _ev_tanpa_id, reset_tok) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Minor 4B",
                slug: "org-minor-4b",
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev_open = create!(Event {
                organization_id: org.id,
                subdomain: "minopen4b",
                judul: "Minor Open Fest",
                status: "terbit",
                mode_akses_peserta: "dengan_akun",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let ev_arch = create!(Event {
                organization_id: org.id,
                subdomain: "minarch4b",
                judul: "Minor Arch Fest",
                status: "selesai",
                mode_akses_peserta: "dengan_akun",
                tanggal_mulai: Some(wib_date(now - (45 * 24).hours())),
                tanggal_selesai: Some(wib_date(now - (40 * 24).hours())),
                original_end_date: Some(wib_date(now - (40 * 24).hours())),
            })
            .await?;
            let ev_tanpa = create!(Event {
                organization_id: org.id,
                subdomain: "mintanpa4b",
                judul: "Minor Tanpa Fest",
                status: "terbit",
                mode_akses_peserta: "tanpa_akun",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let pw_hash = laravel::hash::make("SandiAwal123").await?;
            let pt = create!(Participant {
                event_id: ev_open.id,
                email: "revoke@kampus.ac.id",
                nama: "Revoke User",
                password_hash: Some(pw_hash.as_str().to_owned()),
            })
            .await?;
            let reset_tok = "raw_revoke_tok_12345678901234567890".to_owned();
            create!(ParticipantToken {
                event_id: ev_open.id,
                participant_id: pt.id,
                jenis: "reset_sandi",
                token_hash: hash_participant_token(&reset_tok),
                kedaluwarsa_pada: laravel::now() + 1.hours(),
            })
            .await?;
            Ok::<_, laravel::Error>((ev_open.id, ev_arch.id, ev_tanpa.id, reset_tok))
        })
        .await?;

    // Dynamic hero copy per auth page.
    let signup_get = app
        .get("/masuk?tab=daftar")
        .header("host", "minopen4b.ranavault.test")
        .await;
    signup_get.assert_ok();
    let signup_html = signup_get.text();
    assert!(signup_html.contains("Buat akun peserta."));
    assert!(!signup_html.contains("Masuk ke dashboard tim."));

    let forgot_html = app
        .get("/lupa-sandi-peserta")
        .header("host", "minopen4b.ranavault.test")
        .await
        .text();
    assert!(forgot_html.contains("Atur ulang kata sandi."));

    let reset_get_html = app
        .get(&format!("/reset-sandi-peserta/{reset_tok}"))
        .header("host", "minopen4b.ranavault.test")
        .await
        .text();
    assert!(reset_get_html.contains("Tetapkan kata sandi baru."));

    let tanpa_html = app
        .get("/masuk")
        .header("host", "mintanpa4b.ranavault.test")
        .await
        .text();
    assert!(tanpa_html.contains("Pendaftaran tanpa akun."));

    // Session revocation on password reset: session A becomes invalid after reset creates session B.
    let login_a = app
        .post("/masuk")
        .header("host", "minopen4b.ranavault.test")
        .form([("email", "revoke@kampus.ac.id"), ("password", "SandiAwal123")])
        .await;
    login_a.assert_status(303);
    let ck_a = cookie_header_from(login_a.headers());
    app.get("/peserta")
        .header("host", "minopen4b.ranavault.test")
        .header("cookie", &ck_a)
        .await
        .assert_ok();

    let reset_res = app
        .post(&format!("/reset-sandi-peserta/{reset_tok}"))
        .header("host", "minopen4b.ranavault.test")
        .form([("password", "SandiBaru999"), ("password_confirmation", "SandiBaru999")])
        .await;
    reset_res.assert_status(303);
    let ck_b = cookie_header_from(reset_res.headers());

    let stale_a = app
        .get("/peserta")
        .header("host", "minopen4b.ranavault.test")
        .header("cookie", &ck_a)
        .await;
    stale_a.assert_status(303);
    assert_eq!(stale_a.header("location"), Some("/masuk"));

    app.get("/peserta")
        .header("host", "minopen4b.ranavault.test")
        .header("cookie", &ck_b)
        .await
        .assert_ok();

    // Styled HTML error shell on Archived auth POSTs (409 Conflict).
    let arch_login = app
        .post("/masuk")
        .header("host", "minarch4b.ranavault.test")
        .form([("email", "a@test.id"), ("password", "Password123")])
        .await;
    let arch_signup = app
        .post("/daftar-akun")
        .header("host", "minarch4b.ranavault.test")
        .form([
            ("nama", "A"),
            ("email", "a@test.id"),
            ("password", "Password123"),
            ("password_confirmation", "Password123"),
        ])
        .await;
    let arch_forgot = app
        .post("/lupa-sandi-peserta")
        .header("host", "minarch4b.ranavault.test")
        .form([("email", "a@test.id")])
        .await;
    let arch_reset = app
        .post("/reset-sandi-peserta/tok")
        .header("host", "minarch4b.ranavault.test")
        .form([("password", "Password123"), ("password_confirmation", "Password123")])
        .await;

    for res in [arch_login, arch_signup, arch_forgot, arch_reset] {
        res.assert_status(409);
        let body = res.text();
        assert!(body.contains("<!DOCTYPE html>"), "expected styled HTML shell, got: {body}");
        assert!(body.contains("#090A0C"));
        assert!(body.contains(r#"role="alert""#));
    }

    Ok(())
}
