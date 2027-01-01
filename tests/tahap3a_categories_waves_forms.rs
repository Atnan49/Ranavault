use app::actions::categories::{
    CategoryError, CreatePriceWaveInput, create_price_wave, resolve_active_wave,
};
use app::actions::form_fields::is_sensitive_label;
use app::actions::registrations::{ReserveError, ReserveSeatInput, reserve_seat};
use app::models::{Category, Event, FormField, Organization, OrganizationMember, PriceWave, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

#[test]
fn sensitive_label_blocker_uses_word_boundaries() {
    for bad in [
        "PIN ATM",
        "Masukkan OTP",
        "Password akun",
        "Kata sandi",
        "Nomor kartu",
        "Kartu kredit",
        "CVV",
        "CVC",
        "Kode rahasia",
        "Passcode",
    ] {
        assert!(is_sensitive_label(bad), "expected sensitive label blocked: {bad}");
    }
    for ok in ["Asal kota", "Pimpinan tim", "Instansi / Kampus", "Nomor WhatsApp", "Topik lomba"] {
        assert!(!is_sensitive_label(ok), "false positive on safe label: {ok}");
    }
}

#[laravel::test]
async fn live_price_waves_gap_rejection_and_tahap1_fallback(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Waves",
            slug: "org-waves-3a",
        })
        .await?;
        let event = create!(Event {
            organization_id: org.id,
            subdomain: "waves3a",
            judul: "Waves Fest",
            status: "terbit",
        })
        .await?;

        // Category without waves and without dates stays compatible with Tahap 1.
        let legacy_cat = create!(Category {
            event_id: event.id,
            nama: "Legacy",
            harga: 40_000,
            kuota: 10,
        })
        .await?;
        let legacy_res = reserve_seat(ReserveSeatInput {
            event_id: event.id,
            category_id: legacy_cat.id,
            idempotency_key: "legacy-key-1".to_owned(),
            nama: "Budi".to_owned(),
            email: "budi@kampus.test".to_owned(),
            ttl_minutes: 60,
        })
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(legacy_res.registration.harga_saat_daftar, 40_000);

        // Category with Wave 1 active now (75_000) and Wave 2 starting in +3 days (85_000).
        let wave_cat = create!(Category {
            event_id: event.id,
            nama: "UIUX",
            slug: Some("uiux".to_owned()),
            harga: 99_000,
            kuota: 10,
        })
        .await?;
        let now = laravel::now().timestamp();
        create_price_wave(
            org.id,
            event.id,
            wave_cat.id,
            CreatePriceWaveInput {
                nama: "Early Bird".to_owned(),
                harga: 75_000,
                mulai_pada: now - 24.hours(),
                berakhir_pada: now + 24.hours(),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        // Overlapping wave must fail validation.
        let overlap = create_price_wave(
            org.id,
            event.id,
            wave_cat.id,
            CreatePriceWaveInput {
                nama: "Overlap".to_owned(),
                harga: 80_000,
                mulai_pada: now,
                berakhir_pada: now + (2 * 24).hours(),
            },
        )
        .await;
        assert!(matches!(overlap, Err(CategoryError::Validation(_, _))));

        create_price_wave(
            org.id,
            event.id,
            wave_cat.id,
            CreatePriceWaveInput {
                nama: "Regular".to_owned(),
                harga: 85_000,
                mulai_pada: now + (3 * 24).hours(),
                berakhir_pada: now + (5 * 24).hours(),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        let active_res = reserve_seat(ReserveSeatInput {
            event_id: event.id,
            category_id: wave_cat.id,
            idempotency_key: "wave-key-1".to_owned(),
            nama: "Siti".to_owned(),
            email: "siti@kampus.test".to_owned(),
            ttl_minutes: 60,
        })
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(active_res.registration.harga_saat_daftar, 75_000);

        // Gap check via resolve_active_wave helper.
        let waves = PriceWave::query()
            .filter(PriceWave::category_id.eq(wave_cat.id))
            .get()
            .await?;
        let gap_time: Timestamp = now + (2 * 24).hours();
        assert!(resolve_active_wave(&waves, gap_time).is_none());

        // Move waves to future so current time is in a gap -> ReserveError::RegistrationClosed.
        let gap_cat = create!(Category {
            event_id: event.id,
            nama: "GapCat",
            slug: Some("gapcat".to_owned()),
            harga: 50_000,
            kuota: 10,
        })
        .await?;
        create_price_wave(
            org.id,
            event.id,
            gap_cat.id,
            CreatePriceWaveInput {
                nama: "Nanti".to_owned(),
                harga: 60_000,
                mulai_pada: now + (2 * 24).hours(),
                berakhir_pada: now + (4 * 24).hours(),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        let closed = reserve_seat(ReserveSeatInput {
            event_id: event.id,
            category_id: gap_cat.id,
            idempotency_key: "gap-key-1".to_owned(),
            nama: "Andi".to_owned(),
            email: "andi@kampus.test".to_owned(),
            ttl_minutes: 60,
        })
        .await;
        assert!(matches!(closed, Err(ReserveError::RegistrationClosed)));

        Ok(())
    })
    .await
}

#[laravel::test]
async fn category_delete_guard_archive_form_builder_and_idor(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, ev_a_id, ev_b_id, cat_used_id, sys_field_id, custom_cat_b_id) = app
        .scope(async || {
            let now = laravel::now();
            let owner_a = create!(User::factory() {
                name: "Owner A",
                email: "cat-owner-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let org_a = create!(Organization { nama: "Org A", slug: "cat-org-a" }).await?;
            let org_b = create!(Organization { nama: "Org B", slug: "cat-org-b" }).await?;
            create!(OrganizationMember {
                organization_id: org_a.id,
                user_id: owner_a.id,
                peran: "pemilik",
            })
            .await?;

            let end = app::actions::events::wib_date(now.timestamp() + (10 * 24).hours());
            let start = app::actions::events::wib_date(now.timestamp() + 24.hours());

            let ev_a = create!(Event {
                organization_id: org_a.id,
                subdomain: "cat-eva",
                judul: "Event Cat A",
                status: "draf",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
            })
            .await?;
            let ev_b = create!(Event {
                organization_id: org_b.id,
                subdomain: "cat-evb",
                judul: "Event Cat B",
                status: "draf",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
            })
            .await?;

            let cat_used = create!(Category {
                event_id: ev_a.id,
                nama: "Used Cat",
                slug: Some("used-cat".to_owned()),
                harga: 10_000,
                kuota: 10,
                terisi: 0,
            })
            .await?;
            let cid = cat_used.id as i64;
            let eid = ev_a.id as i64;
            // Expired registration row (terisi == 0) must still block permanent DELETE.
            laravel::db::query!(
                "INSERT INTO registrations (event_id, category_id, idempotency_key, nama, email, status, harga_saat_daftar, kedaluwarsa_pada, kuota_dilepas_pada, created_at, updated_at) VALUES ({eid}, {cid}, 'exp-1', 'Lama', 'lama@kampus.test', 'kedaluwarsa', 10000, NOW() - INTERVAL '1 day', NOW(), NOW(), NOW())"
            )
            .statement()
            .await?;

            let cat_b = create!(Category {
                event_id: ev_b.id,
                nama: "Cat B",
                slug: Some("cat-b".to_owned()),
                harga: 10_000,
                kuota: 10,
            })
            .await?;

            let sys_field = create!(FormField {
                event_id: ev_a.id,
                label: "Nama lengkap",
                jenis: "teks_pendek",
                wajib: true,
                urutan: 0,
                is_system: true,
            })
            .await?;

            Ok::<_, laravel::Error>((owner_a, ev_a.id, ev_b.id, cat_used.id, sys_field.id, cat_b.id))
        })
        .await?;

    // DELETE on category with registrations row must return 409 Conflict.
    let del_res = app
        .delete(&format!("/dashboard/event/{ev_a_id}/kategori/{cat_used_id}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    assert_eq!(del_res.status(), 409);

    // Archiving succeeds and blocks new registrations.
    app.post(&format!("/dashboard/event/{ev_a_id}/kategori/{cat_used_id}/arsipkan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_redirect();

    app.scope(async || {
        let reg = reserve_seat(ReserveSeatInput {
            event_id: ev_a_id,
            category_id: cat_used_id,
            idempotency_key: "arch-key-1".to_owned(),
            nama: "Baru".to_owned(),
            email: "baru@kampus.test".to_owned(),
            ttl_minutes: 60,
        })
        .await;
        assert!(
            matches!(reg, Err(ReserveError::NotFound | ReserveError::RegistrationClosed)),
            "archived category must reject registration"
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // tutup_pada > tanggal_selesai rejected 422.
    let far_future = (laravel::now().timestamp() + (40 * 24).hours()).to_string();
    let bad_close = app
        .post(&format!("/dashboard/event/{ev_a_id}/kategori"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "nama": "Kategori Telat",
            "jenis": "perorangan",
            "anggota_min": 1,
            "anggota_maks": 1,
            "harga": 25000,
            "kuota": 20,
            "tutup_pada": far_future
        }))
        .await;
    assert_eq!(bad_close.status(), 422);

    // Sensitive form label rejected 422; safe label accepted.
    let bad_field = app
        .post(&format!("/dashboard/event/{ev_a_id}/form"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "label": "PIN ATM",
            "jenis": "teks_pendek",
            "wajib": true
        }))
        .await;
    assert_eq!(bad_field.status(), 422);

    app.post(&format!("/dashboard/event/{ev_a_id}/form"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "label": "Pimpinan tim",
            "jenis": "teks_pendek",
            "wajib": false
        }))
        .await
        .assert_redirect();

    // Archiving system field rejected 422.
    let arch_sys = app
        .post(&format!("/dashboard/event/{ev_a_id}/form/{sys_field_id}/arsipkan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    assert_eq!(arch_sys.status(), 422);

        // Cross-org IDOR returns 404.
    app.delete(&format!("/dashboard/event/{ev_b_id}/kategori/{custom_cat_b_id}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    // Malformed tutup_pada must return 422 instead of silently coercing to None.
    let bad_ts = app
        .post(&format!("/dashboard/event/{ev_a_id}/kategori"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "nama": "Bad Date Cat",
            "jenis": "perorangan",
            "anggota_min": 1,
            "anggota_maks": 1,
            "harga": 10000,
            "kuota": 10,
            "tutup_pada": "bukan-tanggal"
        }))
        .await;
    assert_eq!(bad_ts.status(), 422);

    // Perorangan category normalizes anggota_min/anggota_maks to 1.
    app.post(&format!("/dashboard/event/{ev_a_id}/kategori"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "nama": "Solo Norm",
            "jenis": "perorangan",
            "anggota_min": 3,
            "anggota_maks": 5,
            "harga": 15000,
            "kuota": 10
        }))
        .await
        .assert_redirect();

    app.scope(async || {
        let solo = Category::first_where(
            Category::event_id.eq(ev_a_id) & Category::nama.eq("Solo Norm"),
        )
        .await?
        .expect("solo norm category");
        assert_eq!(solo.anggota_min, 1);
        assert_eq!(solo.anggota_maks, 1);

        // reserve_seat rejects Draft event.
        let draft_reg = reserve_seat(ReserveSeatInput {
            event_id: ev_a_id,
            category_id: solo.id,
            idempotency_key: "draft-reg-1".to_owned(),
            nama: "Draf".to_owned(),
            email: "draf@kampus.test".to_owned(),
            ttl_minutes: 60,
        })
        .await;
        assert!(matches!(draft_reg, Err(ReserveError::RegistrationClosed)));
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}
