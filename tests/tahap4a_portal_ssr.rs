use app::actions::events::wib_date;
use app::actions::media::store_event_media;
use app::models::{Category, Event, EventBranding, FormField, Organization, PriceWave, Registration};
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

fn build_multipart(fields: &[(&str, &str)], files: &[(&str, &str, &str, &[u8])]) -> (String, Vec<u8>) {
    let boundary = "----RanavaultTestBoundary4A";
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes(),
        );
    }
    for (field, filename, mime, bytes) in files {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

#[laravel::test]
async fn portal_home_and_category_cta_links_to_daftar_and_disables_when_full(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Himpunan SSR 4A",
            slug: "org-ssr-4a-cta",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "cta4a",
            judul: "CTA 4A Fest",
            status: "terbit",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
            original_end_date: Some(wib_date(now + (5 * 24).hours())),
        })
        .await?;
        create!(Category {
            event_id: ev.id,
            nama: "Terbuka",
            slug: Some("terbuka".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 5,
            terisi: 1,
        })
        .await?;
        create!(Category {
            event_id: ev.id,
            nama: "Penuh",
            slug: Some("penuh".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 2,
            terisi: 2,
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    let home = app.get("/").header("host", "cta4a.ranavault.test").await;
    home.assert_ok();
    let html = home.text();
    assert!(html.contains(r#"href="/kategori/terbuka/daftar""#));
    assert!(!html.contains(r#"href="/kategori/penuh/daftar""#));

    let cat_open = app
        .get("/kategori/terbuka")
        .header("host", "cta4a.ranavault.test")
        .await;
    cat_open.assert_ok();
    assert!(cat_open.text().contains(r#"href="/kategori/terbuka/daftar""#));

    let cat_full = app
        .get("/kategori/penuh")
        .header("host", "cta4a.ranavault.test")
        .await;
    cat_full.assert_ok();
    assert!(!cat_full.text().contains(r#"href="/kategori/penuh/daftar""#));
    assert!(cat_full.text().contains("Kuota penuh"));

    Ok(())
}

#[laravel::test]
async fn portal_daftar_renders_3_step_figcraft_form_and_submits_team_with_private_file_and_redirects_to_status(
    app: Application,
) -> laravel::Result<()> {
    let (file_field_id, choice_field_id, sys_field_id) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Himpunan Arkadia 4A",
                slug: "org-arkadia-4a",
            })
            .await?;
            let qris = store_event_media(org.id, "qris.png", TINY_PNG, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "daftar4a",
                judul: "Arkadia 4A Fest",
                status: "terbit",
                bank_nama: Some("BCA".to_owned()),
                rekening_nomor: Some("1234567890".to_owned()),
                rekening_atas_nama: Some("Bendahara HMIF".to_owned()),
                qris_media_id: Some(qris.id),
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            create!(EventBranding {
                event_id: ev.id,
                template_slug: "lomba",
                nama_penyelenggara: Some("Himpunan Informatika".to_owned()),
                warna_utama: "#DAC6F9",
                font_pasangan: "instrument_serif",
            })
            .await?;
            create!(Category {
                event_id: ev.id,
                nama: "Web Application",
                slug: Some("web-app".to_owned()),
                jenis: "tim",
                anggota_min: 2,
                anggota_maks: 3,
                harga: 85_000,
                kuota: 10,
            })
            .await?;
            let sys = create!(FormField {
                event_id: ev.id,
                label: "Nama lengkap",
                jenis: "teks_pendek",
                wajib: true,
                is_system: true,
            })
            .await?;
            let f_file = create!(FormField {
                event_id: ev.id,
                label: "KTM seluruh anggota",
                jenis: "unggah_berkas",
                wajib: true,
            })
            .await?;
            let f_choice = create!(FormField {
                event_id: ev.id,
                label: "Dari mana tahu lomba ini?",
                jenis: "pilihan_tunggal",
                wajib: true,
                opsi_json: json!(["Instagram", "Dosen"]),
            })
            .await?;
            Ok::<_, laravel::Error>((f_file.id, f_choice.id, sys.id))
        })
        .await?;

    let get_form = app
        .get("/kategori/web-app/daftar")
        .header("host", "daftar4a.ranavault.test")
        .await;
    get_form.assert_ok();
    let form_html = get_form.text();
    assert!(form_html.contains("#090A0C"));
    assert!(form_html.contains("#131417"));
    assert!(form_html.contains("01 Data tim"));
    assert!(form_html.contains("02 Pertanyaan panitia"));
    assert!(form_html.contains("03 Konfirmasi"));
    assert!(form_html.contains("KTM seluruh anggota"));
    assert!(form_html.contains("name=\"idempotency_key\""));
    assert!(form_html.contains("name=\"_token\""), "daftar form must include CSRF _token");
    assert!(form_html.contains("novalidate"), "wizard form must set novalidate so hidden required fields do not block submit");
    assert!(form_html.contains("nextMemberIdx"), "addMember must use monotonic index counter");
    assert!(
        form_html.contains(&format!(r#"for="ans-file-{file_field_id}""#)),
        "unggah_berkas label must target ans-file-<id>"
    );
    assert!(
        !form_html.contains(&format!(r#"for="ans-{choice_field_id}""#)),
        "pilihan_tunggal must not emit broken label for=ans-<id>"
    );
    assert!(form_html.contains("<legend"), "pilihan_tunggal must use fieldset legend");
    assert!(!form_html.contains(&format!("answers[{sys_field_id}]")));

    let choice_name = format!("answers[{choice_field_id}]");
    let file_name = format!("answer_files[{file_field_id}]");
    let (ct, body) = build_multipart(
        &[
            ("idempotency_key", "portal-idem-4a-1"),
            ("nama_tim", "Tim Raka <script>alert(1)</script>"),
            ("asal_instansi", "Universitas Nusantara"),
            ("nama", "Raka Pratama"),
            ("email", "raka@kampus.ac.id"),
            ("whatsapp", "081200000001"),
            ("members[0][nama]", "Nadia Putri"),
            ("members[0][email]", "nadia@kampus.ac.id"),
            ("members[0][whatsapp]", "081200000002"),
            (&choice_name, "Instagram"),
            ("persetujuan_data", "1"),
        ],
        &[(&file_name, "ktm.pdf", "application/pdf", TINY_PDF)],
    );

    let post_res = app
        .post("/kategori/web-app/daftar")
        .header("host", "daftar4a.ranavault.test")
        .header("content-type", &ct)
        .body(body)
        .await;
    post_res.assert_status(303);
    let loc = post_res.header("location").expect("redirect location").to_owned();
    assert!(loc.starts_with("/status/"), "unexpected location: {loc}");

    let status_res = app
        .get(&loc)
        .header("host", "daftar4a.ranavault.test")
        .await;
    status_res.assert_ok();
    let cc = status_res.header("cache-control").unwrap_or("");
    assert!(cc.contains("no-store"));
    assert_eq!(status_res.header("referrer-policy"), Some("no-referrer"));
    let st_html = status_res.text();
    assert!(st_html.contains("1234567890"));
    assert!(st_html.contains("name=\"_token\""), "status proof upload form must include CSRF _token");
    assert!(st_html.contains(&format!("{loc}/qris")));
    assert!(st_html.contains(&format!("{loc}/unggah-bukti")));
    assert!(!st_html.contains("<script>alert(1)</script>"));
    assert!(st_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

    Ok(())
}

#[laravel::test]
async fn portal_status_qris_and_proof_upload_enforce_token_isolation_and_minor_validation(
    app: Application,
) -> laravel::Result<()> {
    let token = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Status 4A",
                slug: "org-status-4a",
            })
            .await?;
            let qris = store_event_media(org.id, "qris-s.png", TINY_PNG, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "status4a",
                judul: "Status Fest",
                status: "terbit",
                qris_media_id: Some(qris.id),
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Lokakarya",
                slug: Some("lokakarya".to_owned()),
                jenis: "individu",
                harga: 45_000,
                kuota: 5,
            })
            .await?;
            let reg = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "st-4a-1",
                nomor_pendaftaran: Some("ST-2027-ABC23".to_owned()),
                status_token: Some("tok_status_valid_12345678901234567890123".to_owned()),
                nama: "Sekar Ayu",
                email: "sekar@kampus.ac.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 45_000,
                kode_unik: 31,
                persetujuan_data: true,
                kedaluwarsa_pada: laravel::now() + 24.hours(),
            })
            .await?;
            Ok::<_, laravel::Error>(reg.status_token.unwrap())
        })
        .await?;

    // Wrong token -> 404.
    app.get("/status/wrong-token")
        .header("host", "status4a.ranavault.test")
        .await
        .assert_status(404);
    app.get("/status/wrong-token/qris")
        .header("host", "status4a.ranavault.test")
        .await
        .assert_status(404);

    // Minor without guardian -> 422 preserving entered text.
    let (mct, mbody) = build_multipart(
        &[
            ("idempotency_key", "minor-fail-4a"),
            ("nama", "Budi Remaja"),
            ("email", "budi@kampus.ac.id"),
            ("whatsapp", "081234567890"),
            ("asal_instansi", "SMA Nusantara"),
            ("persetujuan_data", "1"),
            ("di_bawah_umur", "1"),
        ],
        &[],
    );
    let minor_res = app
        .post("/kategori/lokakarya/daftar")
        .header("host", "status4a.ranavault.test")
        .header("content-type", &mct)
        .body(mbody)
        .await;
    minor_res.assert_status(422);
    assert!(minor_res.text().contains("Budi Remaja"));

    // Valid QRIS download has nosniff and private cache.
    let qris_res = app
        .get(&format!("/status/{token}/qris"))
        .header("host", "status4a.ranavault.test")
        .await;
    qris_res.assert_ok();
    assert_eq!(qris_res.header("x-content-type-options"), Some("nosniff"));
    assert!(qris_res.header("cache-control").unwrap_or("").contains("private"));

    // Upload proof via multipart -> 303 redirect, status becomes Menunggu verifikasi.
    let (uct, ubody) = build_multipart(
        &[("metode", "transfer_bank")],
        &[("bukti_transfer", "bukti.png", "image/png", TINY_PNG)],
    );
    let up_res = app
        .post(&format!("/status/{token}/unggah-bukti"))
        .header("host", "status4a.ranavault.test")
        .header("content-type", &uct)
        .body(ubody)
        .await;
    up_res.assert_status(303);

    let after_html = app
        .get(&format!("/status/{token}"))
        .header("host", "status4a.ranavault.test")
        .await
        .text();
    assert!(after_html.contains("Menunggu verifikasi"));

    app.scope(async || {
        if let Some(p) = app::models::Payment::query().order_by(app::models::Payment::id.desc()).first().await? {
            let _ = storage::delete(&p.berkas_bukti).await;
        }
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn portal_status_hides_upload_after_expiry_and_returns_safe_html_error_on_bad_proof(
    app: Application,
) -> laravel::Result<()> {
    let tok_exp = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Exp Status",
                slug: "org-exp-status-4a",
            })
            .await?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "expst4a",
                judul: "Exp Status Fest",
                status: "terbit",
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "Seminar",
                slug: Some("seminar".to_owned()),
                jenis: "individu",
                harga: 40_000,
                kuota: 5,
            })
            .await?;
            let reg = create!(Registration {
                event_id: ev.id,
                category_id: cat.id,
                idempotency_key: "exp-st-1",
                nomor_pendaftaran: Some("ES-2027-001".to_owned()),
                status_token: Some("tok_exp_status_123456789012345678901234".to_owned()),
                nama: "Telat Bayar",
                email: "telat@kampus.ac.id",
                status: "menunggu_bayar",
                harga_saat_daftar: 40_000,
                kode_unik: 9,
                persetujuan_data: true,
                kedaluwarsa_pada: laravel::now() - 10.minutes(),
            })
            .await?;
            Ok::<_, laravel::Error>(reg.status_token.unwrap())
        })
        .await?;

    let st_res = app
        .get(&format!("/status/{tok_exp}"))
        .header("host", "expst4a.ranavault.test")
        .await;
    st_res.assert_ok();
    let st_html = st_res.text();
    assert!(!st_html.contains("/unggah-bukti"), "expired status must not show upload form");
    assert!(st_html.contains("berakhir") || st_html.contains("ditutup"));

    let (bct, bbody) = build_multipart(
        &[("metode", "transfer_bank")],
        &[("bukti_transfer", "bad.png", "image/png", TINY_PNG)],
    );
    let err_res = app
        .post(&format!("/status/{tok_exp}/unggah-bukti"))
        .header("host", "expst4a.ranavault.test")
        .header("content-type", &bct)
        .body(bbody)
        .await;
    err_res.assert_status(409);
    assert!(err_res.header("content-type").unwrap_or("").contains("text/html"));
    assert!(err_res.header("cache-control").unwrap_or("").contains("no-store"));
    assert_eq!(err_res.header("referrer-policy"), Some("no-referrer"));
    assert!(err_res.text().contains(&format!("/status/{tok_exp}")));

    Ok(())
}

#[laravel::test]
async fn portal_status_hides_raw_token_in_topbar_and_upcoming_category_shows_segera_dibuka(
    app: Application,
) -> laravel::Result<()> {
    let raw_tok = "tok_secret_topbar_check_1234567890123456789".to_owned();
    let tok_clone = raw_tok.clone();
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Minor SSR",
            slug: "org-minor-ssr-4a",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "minor4a",
            judul: "Minor SSR Fest",
            status: "terbit",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (10 * 24).hours())),
            original_end_date: Some(wib_date(now + (10 * 24).hours())),
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "Gelombang Depan",
            slug: Some("gelombang-depan".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 10,
            buka_pada: Some((laravel::now() + (2 * 24).hours()).timestamp()),
        })
        .await?;
        create!(PriceWave {
            category_id: cat.id,
            nama: "Early Bird",
            harga: 40_000,
            mulai_pada: (laravel::now() + (2 * 24).hours()).timestamp(),
            berakhir_pada: (laravel::now() + (5 * 24).hours()).timestamp(),
        })
        .await?;
        create!(Registration {
            event_id: ev.id,
            category_id: cat.id,
            idempotency_key: "minor-ssr-1",
            nomor_pendaftaran: Some("MN-2027-001".to_owned()),
            status_token: Some(tok_clone),
            nama: "Sinta",
            email: "sinta@kampus.ac.id",
            status: "menunggu_bayar",
            harga_saat_daftar: 50_000,
            kode_unik: 12,
            persetujuan_data: true,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    let home_html = app.get("/").header("host", "minor4a.ranavault.test").await.text();
    assert!(home_html.contains("Segera dibuka"), "home must show Segera dibuka for upcoming category");
    assert!(!home_html.contains("Pendaftaran ditutup"), "upcoming category must not say Pendaftaran ditutup");

    let cat_html = app
        .get("/kategori/gelombang-depan")
        .header("host", "minor4a.ranavault.test")
        .await
        .text();
    assert!(cat_html.contains("Segera dibuka"), "category detail must show Segera dibuka");
    assert!(!cat_html.contains("Pendaftaran ditutup"));

    let st_html = app
        .get(&format!("/status/{raw_tok}"))
        .header("host", "minor4a.ranavault.test")
        .await
        .text();
    let host_span = st_html
        .split(r#"class="brand-host">"#)
        .nth(1)
        .and_then(|s| s.split("</span>").next())
        .unwrap_or("");
    assert!(!host_span.contains(&raw_tok), "brand-host must not expose raw status token");
    assert!(host_span.contains("MN-2027-001"), "brand-host should show registration number");

    Ok(())
}
