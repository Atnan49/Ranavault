use app::models::{
    Category, Event, FormField, Organization, OrganizationMember, Payment, Registration,
    RegistrationAnswer, Team, TeamMember, User,
};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];
const TINY_PDF: &[u8] = b"%PDF-1.4\n1 0 obj <<>> endobj\ntrailer <<>>\n%%EOF\n";

async fn seed_member(org_id: u64, email: &str, peran: &str) -> laravel::Result<User> {
    let user = create!(User {
        name: peran,
        email: email,
        password: "hash",
    })
    .await?;
    create!(OrganizationMember {
        organization_id: org_id,
        user_id: user.id,
        peran: peran,
    })
    .await?;
    Ok(user)
}

#[laravel::test]
async fn rbac_allows_pemilik_admin_verifikator_and_blocks_petugas_checkin_with_403(
    app: Application,
) -> laravel::Result<()> {
    let (owner, admin, verif, checkin, ev_id, reg_id, ans_id, pay_id, reg_cancel_id, file_path, proof_path) =
        app.scope(async || {
            let org = create!(Organization {
                nama: "Org RBAC 4A",
                slug: "org-rbac-4a",
            })
            .await?;
            let owner = seed_member(org.id, "owner4a@test.id", "pemilik").await?;
            let admin = seed_member(org.id, "admin4a@test.id", "admin_event").await?;
            let verif = seed_member(org.id, "verif4a@test.id", "verifikator").await?;
            let checkin = seed_member(org.id, "checkin4a@test.id", "petugas_check_in").await?;

            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "rbac4a",
                judul: "RBAC Fest",
                status: "terbit",
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Web App",
                slug: Some("web-app".to_owned()),
                jenis: "tim",
                anggota_min: 1,
                anggota_maks: 3,
                harga: 85_000,
                kuota: 10,
                terisi: 2,
            })
            .await?;
            let field = create!(FormField {
                event_id: ev.id,
                label: "KTM",
                jenis: "unggah_berkas",
            })
            .await?;
            let reg = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "rbac-1",
                nomor_pendaftaran: Some("RB-2027-001".to_owned()),
                status_token: Some("tok_rbac_1_12345678901234567890123456789".to_owned()),
                nama: "Raka",
                email: "raka@test.id",
                status: "menunggu_verifikasi",
                harga_saat_daftar: 85_000,
                kode_unik: 42,
                bukti_diunggah_pada: Some(laravel::now()),
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            let reg_cancel = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "rbac-2",
                nomor_pendaftaran: Some("RB-2027-002".to_owned()),
                status_token: Some("tok_rbac_2_12345678901234567890123456789".to_owned()),
                nama: "Bima",
                email: "bima@test.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 85_000,
                kode_unik: 7,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            let file_path = "reg-files/rbac-ktm.pdf".to_owned();
            storage::put(&file_path, TINY_PDF).await?;
            let ans = create!(RegistrationAnswer {
                registration_id: reg.id,
                form_field_id: field.id,
                berkas_path: Some(file_path.clone()),
                berkas_nama_asli: Some("ktm\"evil\r\n.pdf".to_owned()),
                berkas_mime: Some("application/pdf".to_owned()),
                berkas_ukuran: Some(TINY_PDF.len() as i64),
            })
            .await?;
            let proof_path = "proofs/rbac-proof.pdf".to_owned();
            storage::put(&proof_path, TINY_PDF).await?;
            let pay = create!(Payment {
                registration_id: reg.id,
                berkas_bukti: proof_path.clone(),
                mime_type: "application/pdf",
                metode: "transfer_bank",
                jumlah: 85_042,
                status: "menunggu_verifikasi",
            })
            .await?;

            Ok::<_, laravel::Error>((owner, admin, verif, checkin, ev.id, reg.id, ans.id, pay.id, reg_cancel.id, file_path, proof_path))
        })
        .await?;

    // PetugasCheckIn gets 403 on ALL 7 routes.
    for path in [
        format!("/dashboard/event/{ev_id}/peserta"),
        format!("/dashboard/event/{ev_id}/peserta/{reg_id}"),
        format!("/dashboard/event/{ev_id}/peserta/{reg_id}/berkas/{ans_id}"),
        format!("/dashboard/event/{ev_id}/peserta/{reg_id}/bukti/{pay_id}"),
    ] {
        app.get(&path)
            .acting_as(&checkin)
            .header("host", "ranavault.test")
            .await
            .assert_status(403);
    }
    app.post(&format!("/dashboard/event/{ev_id}/peserta/{reg_id}/setujui"))
        .acting_as(&checkin)
        .header("host", "ranavault.test")
        .await
        .assert_status(403);
    app.post(&format!("/dashboard/event/{ev_id}/peserta/{reg_id}/tolak"))
        .acting_as(&checkin)
        .header("host", "ranavault.test")
        .json(json!({ "alasan_tolak": "Coba tolak" }))
        .await
        .assert_status(403);
    app.post(&format!("/dashboard/event/{ev_id}/peserta/{reg_cancel_id}/batalkan"))
        .acting_as(&checkin)
        .header("host", "ranavault.test")
        .await
        .assert_status(403);

    // Verifikator allowed to view & download, blocked from cancel (403).
    app.get(&format!("/dashboard/event/{ev_id}/peserta"))
        .acting_as(&verif)
        .header("host", "ranavault.test")
        .await
        .assert_ok();
    app.get(&format!("/dashboard/event/{ev_id}/peserta/{reg_id}"))
        .acting_as(&verif)
        .header("host", "ranavault.test")
        .await
        .assert_ok();
    let dl = app
        .get(&format!("/dashboard/event/{ev_id}/peserta/{reg_id}/berkas/{ans_id}"))
        .acting_as(&verif)
        .header("host", "ranavault.test")
        .await;
    dl.assert_ok();
    assert_eq!(dl.header("x-content-type-options"), Some("nosniff"));
    assert!(dl.header("cache-control").unwrap_or("").contains("no-store"));
    let disp = dl.header("content-disposition").unwrap_or("");
    assert!(disp.starts_with("attachment;"));
    assert!(!disp.contains('\r') && !disp.contains('\n'));

    // PDF proof must NEVER render inline even with ?inline=1.
    let pdf_inline = app
        .get(&format!("/dashboard/event/{ev_id}/peserta/{reg_id}/bukti/{pay_id}?inline=1"))
        .acting_as(&verif)
        .header("host", "ranavault.test")
        .await;
    pdf_inline.assert_ok();
    assert!(pdf_inline.header("content-disposition").unwrap_or("").starts_with("attachment;"));

    app.post(&format!("/dashboard/event/{ev_id}/peserta/{reg_cancel_id}/batalkan"))
        .acting_as(&verif)
        .header("host", "ranavault.test")
        .await
        .assert_status(403);

    // AdminEvent can cancel.
    app.post(&format!("/dashboard/event/{ev_id}/peserta/{reg_cancel_id}/batalkan"))
        .acting_as(&admin)
        .header("host", "ranavault.test")
        .header("x-inertia", "true")
        .await
        .assert_status(302);

    // Owner can approve.
    app.post(&format!("/dashboard/event/{ev_id}/peserta/{reg_id}/setujui"))
        .acting_as(&owner)
        .header("host", "ranavault.test")
        .header("x-inertia", "true")
        .await
        .assert_status(302);

    app.scope(async || {
        assert_eq!(Registration::find_or_fail(reg_id).await?.status, "lunas");
        assert_eq!(Registration::find_or_fail(reg_cancel_id).await?.status, "dibatalkan");
        let _ = storage::delete(&file_path).await;
        let _ = storage::delete(&proof_path).await;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn cross_org_isolation_and_image_inline_headers_and_search_filter(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, owner_b, ev_a_id, reg_id, pay_img_id, proof_img_path) = app
        .scope(async || {
            let org_a = create!(Organization { nama: "Org A", slug: "org-a-4a" }).await?;
            let org_b = create!(Organization { nama: "Org B", slug: "org-b-4a" }).await?;
            let owner_a = seed_member(org_a.id, "ownera4a@test.id", "pemilik").await?;
            let owner_b = seed_member(org_b.id, "ownerb4a@test.id", "pemilik").await?;
            let ev_a = create!(Event {
                organization_id: org_a.id,
                subdomain: "orga4a",
                judul: "Org A Fest",
                status: "terbit",
            })
            .await?;
            let cat = create!(Category {
                event_id: ev_a.id,
                nama: "CTF",
                slug: Some("ctf".to_owned()),
                jenis: "tim",
                anggota_min: 1,
                anggota_maks: 3,
                harga: 75_000,
                kuota: 10,
                terisi: 1,
            })
            .await?;
            let reg = create!(Registration {
                event_id: ev_a.id,
                category_id: cat.id,
                idempotency_key: "iso-1",
                nomor_pendaftaran: Some("OA-2027-ZZ99".to_owned()),
                status_token: Some("tok_iso_1_123456789012345678901234567890".to_owned()),
                nama: "Bagas Mahendra",
                email: "bagas@test.id",
                status: "menunggu_verifikasi",
                harga_saat_daftar: 75_000,
                kode_unik: 63,
                bukti_diunggah_pada: Some(laravel::now()),
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            let tm = create!(Team {
                registration_id: reg.id,
                event_id: ev_a.id,
                nama_tim: "Tim Garuda Cyber",
                asal_instansi: "ITB",
            })
            .await?;
            create!(TeamMember {
                team_id: tm.id,
                nama: "Bagas Mahendra",
                email: "bagas@test.id",
                whatsapp: "081233334444",
                peran: "ketua",
                urutan: 0,
            })
            .await?;
            let proof_img_path = "proofs/iso-img.png".to_owned();
            storage::put(&proof_img_path, TINY_PNG).await?;
            let pay = create!(Payment {
                registration_id: reg.id,
                berkas_bukti: proof_img_path.clone(),
                mime_type: "image/png",
                metode: "qris",
                jumlah: 75_063,
                status: "menunggu_verifikasi",
            })
            .await?;
            Ok::<_, laravel::Error>((owner_a, owner_b, ev_a.id, reg.id, pay.id, proof_img_path))
        })
        .await?;

    // Cross-org access returns 404.
    app.get(&format!("/dashboard/event/{ev_a_id}/peserta"))
        .acting_as(&owner_b)
        .header("host", "ranavault.test")
        .await
        .assert_status(404);
    app.get(&format!("/dashboard/event/{ev_a_id}/peserta/{reg_id}"))
        .acting_as(&owner_b)
        .header("host", "ranavault.test")
        .await
        .assert_status(404);
    app.get(&format!("/dashboard/event/{ev_a_id}/peserta/{reg_id}/bukti/{pay_img_id}"))
        .acting_as(&owner_b)
        .header("host", "ranavault.test")
        .await
        .assert_status(404);

    // Image proof with ?inline=1 renders inline with nosniff + no-store.
    let img_res = app
        .get(&format!("/dashboard/event/{ev_a_id}/peserta/{reg_id}/bukti/{pay_img_id}?inline=1"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    img_res.assert_ok();
    assert!(img_res.header("content-disposition").unwrap_or("").starts_with("inline;"));
    assert_eq!(img_res.header("x-content-type-options"), Some("nosniff"));
    assert!(img_res.header("cache-control").unwrap_or("").contains("no-store"));

    // Search matches team name (percent-decoded query).
    let search_res = app
        .get(&format!("/dashboard/event/{ev_a_id}/peserta?q=Garuda%20Cyber&status=menunggu_verifikasi"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    search_res.assert_ok();
    assert!(search_res.text().contains("Tim Garuda Cyber"));

    // Huge page query param must clamp safely without overflow / 500.
    let huge_page = app
        .get(&format!("/dashboard/event/{ev_a_id}/peserta?page=999999999999999999"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    huge_page.assert_ok();
    let idx_body = huge_page.text();
    assert!(
        idx_body.contains(r#""jenis":"#) || idx_body.contains("&quot;jenis&quot;:"),
        "index event prop must include jenis; got snippet: {}",
        &idx_body[..idx_body.len().min(1200)]
    );

    // Detail event prop must also include jenis.
    let detail_res = app
        .get(&format!("/dashboard/event/{ev_a_id}/peserta/{reg_id}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    detail_res.assert_ok();
    let det_body = detail_res.text();
    assert!(
        det_body.contains(r#""jenis":"#) || det_body.contains("&quot;jenis&quot;:"),
        "show event prop must include jenis; got snippet: {}",
        &det_body[..det_body.len().min(1200)]
    );

    app.scope(async || {
        let _ = storage::delete(&proof_img_path).await;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}
