use app::actions::events::{EventPhase, compute_event_phase, contrast_text_for_hex};
use app::models::{
    ActivityLog, BrandKit, Category, Event, EventBranding, EventSection, FormField, Organization,
    OrganizationMember, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan, civil::Date};

#[test]
fn contrast_text_for_hex_meets_wcag_aa() {
    assert_eq!(contrast_text_for_hex("#2F5BD8"), "#FFFFFF");
    assert_eq!(contrast_text_for_hex("#15171A"), "#FFFFFF");
    assert_eq!(contrast_text_for_hex("#FBE180"), "#15171A");
    assert_eq!(contrast_text_for_hex("#D3F59B"), "#15171A");
}

#[laravel::test]
async fn compute_event_phase_respects_wib_end_of_day_and_grace_period(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Phase",
            slug: "org-phase-3a",
        })
        .await?;
        let end = Date::constant(2027, 6, 10);
        let event = create!(Event {
            organization_id: org.id,
            subdomain: "phase3a",
            judul: "Phase Test",
            status: "terbit",
            tanggal_mulai: Some(Date::constant(2027, 6, 1)),
            tanggal_selesai: Some(end),
            original_end_date: Some(end),
            grace_days: 30,
        })
        .await?;

        // 2027-06-10 23:59:00 WIB == 2027-06-10 16:59:00 UTC -> Open
        let before_end: Timestamp = "2027-06-10T16:59:00Z".parse().unwrap();
        assert_eq!(compute_event_phase(&event, before_end), EventPhase::Open);

        // 2027-06-11 00:01:00 WIB == 2027-06-10 17:01:00 UTC -> GraceReadOnly
        let just_after: Timestamp = "2027-06-10T17:01:00Z".parse().unwrap();
        assert_eq!(
            compute_event_phase(&event, just_after),
            EventPhase::GraceReadOnly
        );

        // 30 days later (still within grace) -> GraceReadOnly
        let day_30: Timestamp = "2027-07-10T16:59:00Z".parse().unwrap();
        assert_eq!(compute_event_phase(&event, day_30), EventPhase::GraceReadOnly);

        // 30 days + 1 minute later -> Archived
        let after_grace: Timestamp = "2027-07-10T17:01:00Z".parse().unwrap();
        assert_eq!(compute_event_phase(&event, after_grace), EventPhase::Archived);

        let mut manual_archived = event.clone();
        manual_archived.status = "selesai".to_owned();
        assert_eq!(
            compute_event_phase(&manual_archived, before_end),
            EventPhase::Archived
        );

        let mut blocked = event.clone();
        blocked.status = "diblokir".to_owned();
        assert_eq!(compute_event_phase(&blocked, before_end), EventPhase::Blocked);

        Ok(())
    })
    .await
}

#[laravel::test]
async fn draft_creation_inherits_brand_kit_and_seeds_sections_and_system_fields(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org_id) = app
        .scope(async || {
            let owner = create!(User::factory() {
                name: "Wizard Owner",
                email: "wizard-owner@kampus.test",
            })
            .await?;
            let org = create!(Organization {
                nama: "HMTI Kampus",
                slug: "hmti-wizard-3a",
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
                nama_penyelenggara: Some("HMTI Nusantara".to_owned()),
                warna_utama: "#1D6F5E",
                font_pasangan: "instrument_serif",
            })
            .await?;
            Ok::<_, laravel::Error>((owner, org.id))
        })
        .await?;

    let res = app
        .post("/dashboard/buat")
        .acting_as(&owner)
        .header("host", "ranavault.test")
        .json(json!({
            "judul": "Olimpiade Sains 2027",
            "jenis": "lomba",
            "deskripsi_singkat": "Kompetisi sains tahunan.",
            "jadwal_teks": "10 Agustus 2027",
            "lokasi": "Aula Barat",
            "tanggal_mulai": "2027-08-01",
            "tanggal_selesai": "2027-08-10"
        }))
        .await;
    assert_eq!(res.status(), 302, "expected redirect to wizard step 2, got {}", res.status());

    app.scope(async || {
        let event = Event::first_where(Event::organization_id.eq(org_id))
            .await?
            .expect("draft event created");
        assert_eq!(event.status, "draf");
        assert!(!event.subdomain_terpilih);

        let branding = EventBranding::first_where(EventBranding::event_id.eq(event.id))
            .await?
            .expect("branding created");
        assert_eq!(branding.warna_utama, "#1D6F5E");
        assert_eq!(branding.font_pasangan, "instrument_serif");
        assert_eq!(branding.nama_penyelenggara.as_deref(), Some("HMTI Nusantara"));
        assert_eq!(branding.template_slug, "lomba");

        let sections = EventSection::query()
            .filter(EventSection::event_id.eq(event.id))
            .get()
            .await?;
        assert_eq!(sections.len(), 3);

        let fields = FormField::query()
            .filter(FormField::event_id.eq(event.id))
            .get()
            .await?;
        assert_eq!(fields.len(), 2);
        assert!(fields.iter().all(|f| f.is_system));

        let logged = ActivityLog::first_where(
            ActivityLog::organization_id.eq(Some(org_id))
                & ActivityLog::aksi.eq("event.created"),
        )
        .await?;
        assert!(logged.is_some());
        Ok(())
    })
    .await
}

#[laravel::test]
async fn rbac_idor_publish_validation_and_post_publish_locks(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, admin_a, verifier_a, checkin_a, _owner_b, event_a_id, event_b_id) = app
        .scope(async || {
            let now = laravel::now();
            let owner_a = create!(User::factory() {
                name: "Owner A",
                email: "ev-owner-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let admin_a = create!(User::factory() {
                name: "Admin A",
                email: "ev-admin-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let verifier_a = create!(User::factory() {
                name: "Verif A",
                email: "ev-verif-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let checkin_a = create!(User::factory() {
                name: "Checkin A",
                email: "ev-checkin-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let owner_b = create!(User::factory() {
                name: "Owner B",
                email: "ev-owner-b@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;

            let org_a = create!(Organization { nama: "Org A", slug: "ev-org-a" }).await?;
            let org_b = create!(Organization { nama: "Org B", slug: "ev-org-b" }).await?;

            for (uid, role) in [
                (owner_a.id, "pemilik"),
                (admin_a.id, "admin_event"),
                (verifier_a.id, "verifikator"),
                (checkin_a.id, "petugas_check_in"),
            ] {
                create!(OrganizationMember {
                    organization_id: org_a.id,
                    user_id: uid,
                    peran: role,
                })
                .await?;
            }
            create!(OrganizationMember {
                organization_id: org_b.id,
                user_id: owner_b.id,
                peran: "pemilik",
            })
            .await?;

            let now_ts = laravel::now().timestamp();
            let end = app::actions::events::wib_date(now_ts + (10 * 24).hours());
            let start = app::actions::events::wib_date(now_ts + 24.hours());

            let ev_a = create!(Event {
                organization_id: org_a.id,
                subdomain: "draf-eva3a",
                judul: "Event A",
                status: "draf",
                jenis: "lomba",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
                subdomain_terpilih: false,
            })
            .await?;
            create!(EventBranding {
                event_id: ev_a.id,
                template_slug: "lomba",
                nama_penyelenggara: Some("Org A".to_owned()),
            })
            .await?;

            let ev_b = create!(Event {
                organization_id: org_b.id,
                subdomain: "draf-evb3a",
                judul: "Event B",
                status: "draf",
                jenis: "seminar",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
                subdomain_terpilih: true,
            })
            .await?;
            create!(EventBranding {
                event_id: ev_b.id,
                template_slug: "seminar",
                nama_penyelenggara: Some("Org B".to_owned()),
            })
            .await?;

            Ok::<_, laravel::Error>((
                owner_a, admin_a, verifier_a, checkin_a, owner_b, ev_a.id, ev_b.id,
            ))
        })
        .await?;

    // Verifikator and petugas_check_in: forbidden on create/edit, allowed on summary GET.
    app.get("/dashboard/buat")
        .acting_as(&verifier_a)
        .header("host", "ranavault.test")
        .await
        .assert_forbidden();
    app.get("/dashboard/buat")
        .acting_as(&checkin_a)
        .header("host", "ranavault.test")
        .await
        .assert_forbidden();
    app.get(&format!("/dashboard/event/{event_a_id}"))
        .acting_as(&verifier_a)
        .header("host", "ranavault.test")
        .await
        .assert_ok();
    app.get(&format!("/dashboard/event/{event_a_id}"))
        .acting_as(&checkin_a)
        .header("host", "ranavault.test")
        .await
        .assert_ok();

    // Cross-org IDOR returns 404.
    app.get(&format!("/dashboard/event/{event_b_id}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();
    app.delete(&format!("/dashboard/event/{event_b_id}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();
    app.post(&format!("/dashboard/event/{event_b_id}/terbitkan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    // Admin event cannot delete draft event (owner only).
    app.delete(&format!("/dashboard/event/{event_a_id}"))
        .acting_as(&admin_a)
        .header("host", "ranavault.test")
        .await
        .assert_forbidden();

    // Publish fails without chosen subdomain and without active category.
    let fail_pub = app
        .post(&format!("/dashboard/event/{event_a_id}/terbitkan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    assert_eq!(fail_pub.status(), 422);

    // Choose valid subdomain + add active category.
    app.put(&format!("/dashboard/event/{event_a_id}/buat/2"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "subdomain": "arkadia-3a-test",
            "template_slug": "lomba",
            "nama_penyelenggara": "Org A",
            "warna_utama": "#2F5BD8",
            "font_pasangan": "inter"
        }))
        .await
        .assert_redirect();

    app.scope(async || {
        create!(Category {
            event_id: event_a_id,
            nama: "UI/UX",
            slug: Some("ui-ux".to_owned()),
            harga: 50_000,
            kuota: 50,
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // Unverified owner cannot publish.
    let unverified_owner = app
        .scope(async || {
            let uid = owner_a.id as i64;
            laravel::db::query!("UPDATE users SET email_verified_at = NULL WHERE id = {uid}")
                .update()
                .await?;
            User::find_or_fail(owner_a.id).await
        })
        .await?;
    let unverified_pub = app
        .post(&format!("/dashboard/event/{event_a_id}/terbitkan"))
        .acting_as(&unverified_owner)
        .header("host", "ranavault.test")
        .await;
    assert!(unverified_pub.status() == 403 || unverified_pub.status() == 422);

    // Restore verification and publish.
    let verified_owner = app
        .scope(async || {
            let uid = owner_a.id as i64;
            laravel::db::query!("UPDATE users SET email_verified_at = NOW() WHERE id = {uid}")
                .update()
                .await?;
            User::find_or_fail(owner_a.id).await
        })
        .await?;
    app.post(&format!("/dashboard/event/{event_a_id}/terbitkan"))
        .acting_as(&verified_owner)
        .header("host", "ranavault.test")
        .await
        .assert_redirect();

    // Post-publish: lock subdomain/jenis, allow +15 days, reject +31 days.
    let (orig_end, plus_15, plus_31) = app
        .scope(async || {
            let ev = Event::find_or_fail(event_a_id).await?;
            assert_eq!(ev.status, "terbit");
            let orig = ev.original_end_date.expect("original_end_date locked");
            let p15 = orig.checked_add(15.days()).unwrap();
            let p31 = orig.checked_add(31.days()).unwrap();
            Ok::<_, laravel::Error>((orig, p15, p31))
        })
        .await?;

    let bad_sub = app
        .put(&format!("/dashboard/event/{event_a_id}/buat/2"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "subdomain": "ganti-subdomain",
            "template_slug": "lomba",
            "nama_penyelenggara": "Org A",
            "warna_utama": "#2F5BD8",
            "font_pasangan": "inter"
        }))
        .await;
    assert_eq!(bad_sub.status(), 422);

    let bad_jenis = app
        .put(&format!("/dashboard/event/{event_a_id}/buat/1"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "judul": "Event A",
            "jenis": "seminar",
            "tanggal_selesai": orig_end.to_string()
        }))
        .await;
    assert_eq!(bad_jenis.status(), 422);

    let bad_extend = app
        .put(&format!("/dashboard/event/{event_a_id}/pengaturan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "tanggal_selesai": plus_31.to_string()
        }))
        .await;
    assert_eq!(bad_extend.status(), 422);

    app.put(&format!("/dashboard/event/{event_a_id}/pengaturan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "tanggal_selesai": plus_15.to_string()
        }))
        .await
        .assert_redirect();

    // Malformed tanggal_selesai returns 422 instead of silently keeping old date.
    let bad_date = app
        .put(&format!("/dashboard/event/{event_a_id}/buat/1"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "judul": "Event A",
            "jenis": "lomba",
            "tanggal_selesai": "2027-99-99"
        }))
        .await;
    assert_eq!(bad_date.status(), 422);

    // Archive event, then verify edits are rejected.
    app.post(&format!("/dashboard/event/{event_a_id}/arsipkan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_redirect();

    let after_archive = app
        .put(&format!("/dashboard/event/{event_a_id}/pengaturan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "tanggal_selesai": orig_end.to_string()
        }))
        .await;
    assert_eq!(after_archive.status(), 422);

    Ok(())
}
