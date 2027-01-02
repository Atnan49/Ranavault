use app::actions::events::wib_date;
use app::actions::media::store_event_media;
use app::models::{Category, Event, EventBranding, EventReport, EventSection, Organization, PriceWave};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];

#[laravel::test]
async fn portal_ssr_renders_opengraph_escapes_xss_and_shows_category_details(
    app: Application,
) -> laravel::Result<()> {
    let (poster_tok, cat_slug) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "UKM <Teknologi>",
                slug: "ukm-xss-3a",
            })
            .await?;
            let poster = store_event_media(org.id, "poster.png", TINY_PNG, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let now = laravel::now().timestamp();
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "xssfest3a",
                judul: r#"Lomba <script>alert(1)</script> "Keren" & 'Seru'"#,
                status: "terbit",
                jenis: "lomba",
                deskripsi_singkat: Some(r#"Deskripsi <b>bahaya</b> & "uji""#.to_owned()),
                tanggal_mulai: Some(wib_date(now - 24.hours())),
                tanggal_selesai: Some(wib_date(now + (5 * 24).hours())),
                original_end_date: Some(wib_date(now + (5 * 24).hours())),
            })
            .await?;
            create!(EventBranding {
                event_id: ev.id,
                template_slug: "lomba",
                nama_penyelenggara: Some("UKM <Teknologi>".to_owned()),
                warna_utama: "#2F5BD8",
                font_pasangan: "inter",
                poster_media_id: Some(poster.id),
            })
            .await?;
            create!(EventSection {
                event_id: ev.id,
                jenis: "faq",
                isi_json: json!([{ "tanya": "Apa <script>?", "jawab": "Aman & \"teruji\"" }]),
                urutan: 1,
                tampil: true,
            })
            .await?;
            let cat = create!(Category {
                event_id: ev.id,
                nama: "UI/UX Challenge",
                slug: Some("ui-ux".to_owned()),
                jenis: "tim",
                anggota_min: 2,
                anggota_maks: 3,
                harga: 100_000,
                kuota: 20,
                terisi: 5,
                bobot_penilaian: Some(json!([
                    { "kriteria": "Riset", "persen": 40 },
                    { "kriteria": "Desain", "persen": 60 }
                ])),
            })
            .await?;
            create!(PriceWave {
                category_id: cat.id,
                nama: "Early Bird",
                harga: 75_000,
                mulai_pada: now - 24.hours(),
                berakhir_pada: now + 24.hours(),
            })
            .await?;
            Ok::<_, laravel::Error>((poster.public_token, "ui-ux".to_owned()))
        })
        .await?;

    let home = app.get("/").header("host", "xssfest3a.ranavault.test").await;
    home.assert_ok();
    let home_body = home.text();
    assert!(
        !home_body.contains("<script>alert(1)</script>"),
        "raw unescaped script must not appear in SSR HTML"
    );
    assert!(home_body.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(home_body.contains("&quot;Keren&quot;"));
    assert!(home_body.contains("&#39;Seru&#39;"));
    assert!(home_body.contains("og:description"));
    assert!(home_body.contains("og:image"));
    assert!(home_body.contains(&poster_tok));
    assert!(home_body.contains("summary_large_image"));
    assert!(home_body.contains("UKM &lt;Teknologi&gt;"));
    assert!(home_body.contains("Ranavault"));
    assert!(home_body.contains("Laporkan Event"));

    let cat_page = app
        .get(&format!("/kategori/{cat_slug}"))
        .header("host", "xssfest3a.ranavault.test")
        .await;
    cat_page.assert_ok();
    cat_page.assert_see("UI/UX Challenge");
    cat_page.assert_see("Early Bird");
    cat_page.assert_see("Aktif");
    cat_page.assert_see("Riset");
    cat_page.assert_see("40%");
    cat_page.assert_see("/kategori/ui-ux/daftar");
    cat_page.assert_see("Daftar sekarang");

    Ok(())
}

#[laravel::test]
async fn grace_period_blocks_new_registration_but_allows_proof_and_archive_locks_portal(
    app: Application,
) -> laravel::Result<()> {
    let (ev_grace_id, cat_grace_id, _ended_5d) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Panitia Tenggang",
                slug: "org-tenggang-3a",
            })
            .await?;
            let now = laravel::now().timestamp();
            let start_open = wib_date(now - (10 * 24).hours());
            let end_open = wib_date(now + (2 * 24).hours());
            let ended_5d = wib_date(now - (5 * 24).hours());
            let ev_grace = create!(Event {
                organization_id: org.id,
                subdomain: "tenggang3a",
                judul: "Event Tenggang 3A",
                status: "terbit",
                tanggal_mulai: Some(start_open),
                tanggal_selesai: Some(end_open),
                original_end_date: Some(end_open),
                grace_days: 30,
            })
            .await?;
            create!(EventBranding {
                event_id: ev_grace.id,
                template_slug: "seminar",
                nama_penyelenggara: Some("Panitia Tenggang".to_owned()),
            })
            .await?;
            let cat = create!(Category {
                event_id: ev_grace.id,
                nama: "Sesi Umum",
                slug: Some("sesi-umum".to_owned()),
                harga: 50_000,
                kuota: 10,
                terisi: 0,
            })
            .await?;

            // Ended 35 days ago -> Archived.
            let ended_35d = wib_date(now - (35 * 24).hours());
            let ev_arch = create!(Event {
                organization_id: org.id,
                subdomain: "arsip3a",
                judul: "Event Arsip 3A",
                status: "terbit",
                tanggal_mulai: Some(wib_date(now - (40 * 24).hours())),
                tanggal_selesai: Some(ended_35d),
                original_end_date: Some(ended_35d),
                grace_days: 30,
            })
            .await?;
            create!(EventBranding {
                event_id: ev_arch.id,
                template_slug: "komunitas",
                nama_penyelenggara: Some("Panitia Arsip".to_owned()),
            })
            .await?;
            create!(Category {
                event_id: ev_arch.id,
                nama: "Lari 5K",
                slug: Some("lari-5k".to_owned()),
                harga: 100_000,
                kuota: 50,
            })
            .await?;

            Ok::<_, laravel::Error>((ev_grace.id, cat.id, ended_5d))
        })
        .await?;

    // Register while event is still Open to obtain a real portal-signed upload URL.
    let reg_open = app
        .post(&format!("/daftar/{cat_grace_id}"))
        .header("host", "tenggang3a.ranavault.test")
        .json(json!({
            "idempotency_key": "grace-reg-1",
            "nama": "Dina",
            "email": "dina@kampus.test"
        }))
        .await;
    reg_open.assert_status(201);
    let reg_json: serde_json::Value = serde_json::from_str(&reg_open.text()).unwrap();
    let reg_grace_id = reg_json["registration"]["id"].as_u64().unwrap();
    let upload_url = reg_json["upload_url"].as_str().unwrap().to_owned();

    // Move event end date into the past (5 days ago -> GraceReadOnly).
    app.scope(async || {
        let eid = ev_grace_id as i64;
        db::query!(
            "UPDATE events SET tanggal_selesai = (CURRENT_DATE - 5), original_end_date = (CURRENT_DATE - 5) WHERE id = {eid}"
        )
        .update()
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // Grace period portal still visible with "Pendaftaran ditutup" and hides active wave labels.
    let grace_home = app.get("/").header("host", "tenggang3a.ranavault.test").await;
    grace_home.assert_ok();
    grace_home.assert_see("Pendaftaran ditutup");
    assert!(!grace_home.text().contains("Aktif:"));
    assert!(!grace_home.text().contains("Sisa "));

    // New registration blocked with 409.
    let reg_res = app
        .post(&format!("/daftar/{cat_grace_id}"))
        .header("host", "tenggang3a.ranavault.test")
        .json(json!({
            "idempotency_key": "late-reg-1",
            "nama": "Telat",
            "email": "telat@kampus.test"
        }))
        .await;
    assert_eq!(reg_res.status(), 409);

    // Proof upload for existing unexpired registration still accepted during grace period.
    let fallback = format!("/status/{reg_grace_id}/bukti");
    let path_and_query = upload_url
        .find("/status/")
        .map(|i| &upload_url[i..])
        .unwrap_or(&fallback);
    let proof_res = app
        .post(path_and_query)
        .header("host", "tenggang3a.ranavault.test")
        .header("content-type", "application/octet-stream")
        .body(TINY_PNG.to_vec())
        .await;
    proof_res.assert_ok();

    // Archived portal renders archive state on both `/` and `/kategori/{slug}`.
    let arch_home = app.get("/").header("host", "arsip3a.ranavault.test").await;
    arch_home.assert_ok();
    arch_home.assert_see("Event ini telah selesai");
    arch_home.assert_see("Panitia Arsip");

    let arch_cat = app
        .get("/kategori/lari-5k")
        .header("host", "arsip3a.ranavault.test")
        .await;
    arch_cat.assert_ok();
    arch_cat.assert_see("Event ini telah selesai");

    Ok(())
}

#[laravel::test]
async fn report_endpoint_hashes_ip_and_rate_limits_sixth_request(
    app: Application,
) -> laravel::Result<()> {
    let event_id = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Report",
                slug: "org-report-3a",
            })
            .await?;
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "lapor3a",
                judul: "Event Lapor",
                status: "terbit",
            })
            .await?;
            Ok::<_, laravel::Error>(ev.id)
        })
        .await?;

    let reasons = ["penipuan", "penyamaran", "konten_terlarang", "lainnya", "penipuan"];
    for (i, reason) in reasons.iter().enumerate() {
        let res = app
            .post("/lapor")
            .header("host", "lapor3a.ranavault.test")
            .json(json!({
                "kategori_alasan": reason,
                "alasan": format!("Laporan uji ke-{}", i + 1),
                "pelapor_email": "pelapor@kampus.test"
            }))
            .await;
        assert!(res.status() == 200 || res.status() == 201 || res.status() == 302);
    }

    let sixth = app
        .post("/lapor")
        .header("host", "lapor3a.ranavault.test")
        .json(json!({
            "kategori_alasan": "penipuan",
            "alasan": "Laporan ke-6"
        }))
        .await;
    assert_eq!(sixth.status(), 429);

    app.scope(async || {
        let reports = EventReport::query()
            .filter(EventReport::event_id.eq(event_id))
            .get()
            .await?;
        assert_eq!(reports.len(), 5);
        for r in reports {
            let hash = r.ip_hash.unwrap_or_default();
            assert_eq!(hash.len(), 64, "ip_hash must be SHA-256 hex");
            assert!(!hash.contains("127.0.0.1"));
        }
        Ok(())
    })
    .await
}
