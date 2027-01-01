use app::actions::announcements::{AnnouncementInput, create_announcement};
use app::actions::branding::{publish_branding, save_branding_draft};
use app::actions::documents::create_document_version;
use app::actions::media::{store_event_document, store_event_media};
use app::models::{Category, Event, EventBranding, EventSection, Organization, OrganizationMember, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];
const TINY_PDF: &[u8] = b"%PDF-1.4\n1 0 obj<<>>endobj\n%%EOF\n";

#[laravel::test]
async fn portal_documents_announcements_studio_theming_and_og(
    app: Application,
) -> laravel::Result<()> {
    let (pub_v2_tok, peserta_tok, mascot_tok, archived_doc_tok) = app
        .scope(async || {
            let now = laravel::now();
            let user = create!(User::factory() {
                name: "Portal Owner",
                email: "portal3b@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let org = create!(Organization { nama: "HIMA 3B", slug: "hima-3b" }).await?;
            create!(OrganizationMember {
                organization_id: org.id,
                user_id: user.id,
                peran: "pemilik",
            })
            .await?;

            let start = app::actions::events::wib_date(now.timestamp() + 24.hours());
            let end = app::actions::events::wib_date(now.timestamp() + (10 * 24).hours());
            let ev = create!(Event {
                organization_id: org.id,
                subdomain: "portal3b",
                judul: "Festival Karya 3B",
                deskripsi_singkat: Some("Portal uji lengkap 3B.".to_owned()),
                status: "terbit",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
                original_end_date: Some(end),
            })
            .await?;
            create!(EventBranding {
                event_id: ev.id,
                template_slug: "lomba",
                nama_penyelenggara: Some("HIMA 3B".to_owned()),
            })
            .await?;
            create!(EventSection {
                event_id: ev.id,
                jenis: "linimasa",
                isi_json: json!([{ "tanggal": "10 Mei", "judul": "Pembukaan Karya" }]),
                urutan: 0,
                tampil: true,
            })
            .await?;

            let mascot = store_event_media(org.id, "maskot.png", TINY_PNG, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create!(Category {
                event_id: ev.id,
                nama: "UI Design",
                slug: Some("ui-design".to_owned()),
                harga: 75_000,
                kuota: 30,
                image_media_id: Some(mascot.id),
            })
            .await?;

            // Public document v1 and v2, plus peserta-only doc.
            let m_v1 = store_event_document(org.id, "guide-v1.html", TINY_PDF, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create_document_version(
                org.id,
                ev.id,
                user.id,
                "Rulebook v1",
                Some("rulebook"),
                "umum",
                m_v1.id,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            let m_v2 = store_event_document(org.id, "guide-v2.html", TINY_PDF, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create_document_version(
                org.id,
                ev.id,
                user.id,
                "Rulebook Final",
                Some("rulebook"),
                "umum",
                m_v2.id,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            let m_p = store_event_document(org.id, "secret.pdf", TINY_PDF, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create_document_version(
                org.id,
                ev.id,
                user.id,
                "Soal Rahasia",
                Some("soal"),
                "peserta",
                m_p.id,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            // Announcements: pinned with XSS payload, regular public, draft, and peserta-only.
            create_announcement(
                org.id,
                ev.id,
                user.id,
                AnnouncementInput {
                    judul: "Info <script>alert(1)</script> Penting".to_owned(),
                    isi: "Baris satu\n<script>alert(2)</script>".to_owned(),
                    akses: "umum".to_owned(),
                    disematkan: true,
                    kirim_email: false,
                    terbitkan: true,
                },
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create_announcement(
                org.id,
                ev.id,
                user.id,
                AnnouncementInput {
                    judul: "Pengumuman Biasa".to_owned(),
                    isi: "Isi pengumuman biasa.".to_owned(),
                    akses: "umum".to_owned(),
                    disematkan: false,
                    kirim_email: false,
                    terbitkan: true,
                },
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create_announcement(
                org.id,
                ev.id,
                user.id,
                AnnouncementInput {
                    judul: "Pengumuman Draf".to_owned(),
                    isi: "Jangan tampil.".to_owned(),
                    akses: "umum".to_owned(),
                    disematkan: false,
                    kirim_email: false,
                    terbitkan: false,
                },
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            create_announcement(
                org.id,
                ev.id,
                user.id,
                AnnouncementInput {
                    judul: "Pengumuman Khusus Peserta".to_owned(),
                    isi: "Rahasia peserta.".to_owned(),
                    akses: "peserta".to_owned(),
                    disematkan: false,
                    kirim_email: false,
                    terbitkan: true,
                },
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            // Studio branding: custom order, jalur timeline, gradient preset, custom istilah.
            save_branding_draft(
                org.id,
                ev.id,
                json!({
                    "gaya_linimasa": "jalur",
                    "section_order_json": ["pengumuman", "linimasa", "dokumen", "kategori", "faq", "kontak"],
                    "section_styles_json": {
                        "kategori": { "tampil": true, "mode": "gradient", "preset": "samudra" }
                    },
                    "decorations_json": {},
                    "istilah_json": { "cta_label": "Daftar Cabang" }
                }),
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            publish_branding(org.id, ev.id, user.id)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            // Archived event for /dokumen & /pengumuman archive page + 404 download check.
            let arch = create!(Event {
                organization_id: org.id,
                subdomain: "arsip3b",
                judul: "Event Arsip 3B",
                status: "selesai",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
                original_end_date: Some(end),
            })
            .await?;
            let arch_media = store_event_document(org.id, "old.pdf", TINY_PDF, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let aid = arch.id as i64;
            let amid = arch_media.id as i64;
            laravel::db::query!(
                "INSERT INTO event_documents (event_id, media_file_id, group_key, judul, versi, akses, created_at, updated_at) VALUES ({aid}, {amid}, 'old', 'Old PDF', 1, 'umum', NOW(), NOW())"
            )
            .statement()
            .await?;

            Ok::<_, laravel::Error>((
                m_v2.public_token,
                m_p.public_token,
                mascot.public_token,
                arch_media.public_token,
            ))
        })
        .await?;

    // 1. GET /dokumen
    let docs_res = app
        .get("/dokumen")
        .header("host", "portal3b.ranavault.test")
        .await;
    docs_res.assert_ok();
    let docs_html = docs_res.text();
    assert!(docs_html.contains("Rulebook Final"));
    assert!(docs_html.contains("v2"));
    assert!(docs_html.contains("Rulebook v1"));
    assert!(!docs_html.contains("Soal Rahasia"));

    // 2. GET /dokumen/{token_peserta} -> 404
    app.get(&format!("/dokumen/{peserta_tok}"))
        .header("host", "portal3b.ranavault.test")
        .await
        .assert_not_found();

    // 3. GET /dokumen/{token_umum} PDF headers
    let dl = app
        .get(&format!("/dokumen/{pub_v2_tok}"))
        .header("host", "portal3b.ranavault.test")
        .await;
    dl.assert_ok();
    let ct = dl.header("content-type").unwrap_or("");
    let cd = dl.header("content-disposition").unwrap_or("");
    let nosniff = dl.header("x-content-type-options").unwrap_or("");
    let csp = dl.header("content-security-policy").unwrap_or("");
    let ref_pol = dl.header("referrer-policy").unwrap_or("");
    let cc = dl.header("cache-control").unwrap_or("");
    assert!(ct.contains("application/pdf"), "ct={ct}");
    assert!(cd.contains("attachment") && cd.contains(".pdf"), "cd={cd}");
    assert_eq!(nosniff, "nosniff");
    assert!(csp.contains("default-src 'none'"), "csp={csp}");
    assert_eq!(ref_pol, "no-referrer");
    assert!(cc.contains("max-age=300"), "cc={cc}");

    // 4. Archived event /dokumen & /pengumuman & /dokumen/{token}
    let arch_docs = app
        .get("/dokumen")
        .header("host", "arsip3b.ranavault.test")
        .await;
    arch_docs.assert_ok();
    assert!(arch_docs.text().contains("Event ini telah selesai"));

    let arch_ann = app
        .get("/pengumuman")
        .header("host", "arsip3b.ranavault.test")
        .await;
    arch_ann.assert_ok();
    assert!(arch_ann.text().contains("Event ini telah selesai"));

    app.get(&format!("/dokumen/{archived_doc_tok}"))
        .header("host", "arsip3b.ranavault.test")
        .await
        .assert_not_found();

    // 5. GET /pengumuman escaping, pinning, filtering
    let ann_res = app
        .get("/pengumuman")
        .header("host", "portal3b.ranavault.test")
        .await;
    ann_res.assert_ok();
    let ann_html = ann_res.text();
    assert!(!ann_html.contains("<script>"));
    assert!(ann_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(ann_html.contains("Pengumuman Biasa"));
    assert!(!ann_html.contains("Pengumuman Draf"));
    assert!(!ann_html.contains("Pengumuman Khusus Peserta"));
    let pin_pos = ann_html.find("alert(1)").expect("pinned pos");
    let reg_pos = ann_html.find("Pengumuman Biasa").expect("regular pos");
    assert!(pin_pos < reg_pos, "pinned announcement must appear first");

    // 6. GET / respects section_order_json, gaya_linimasa, istilah_json, gradient preset, reduced-motion
    let home_res = app
        .get("/")
        .header("host", "portal3b.ranavault.test")
        .await;
    home_res.assert_ok();
    let home_html = home_res.text();
    assert!(home_html.contains("Daftar Cabang"));
    assert!(home_html.contains("timeline-jalur"));
    assert!(home_html.contains("linear-gradient(135deg, #0E2A47 0%, #1D5B79 100%)"));
    assert!(home_html.contains("prefers-reduced-motion"));
    assert!(home_html.contains("/dokumen"));
    assert!(home_html.contains("/pengumuman"));
    let pos_ann = home_html.find("id=\"pengumuman\"").expect("pengumuman section");
    let pos_lin = home_html.find("id=\"linimasa\"").expect("linimasa section");
    let pos_doc = home_html.find("id=\"dokumen\"").expect("dokumen section");
    let pos_kat = home_html.find("id=\"kategori\"").expect("kategori section");
    assert!(pos_ann < pos_lin && pos_lin < pos_doc && pos_doc < pos_kat);

    // 7. GET /kategori/{slug} has og:url, og:image (mascot), twitter:card, mascot img
    let cat_res = app
        .get("/kategori/ui-design")
        .header("host", "portal3b.ranavault.test")
        .await;
    cat_res.assert_ok();
    let cat_html = cat_res.text();
    assert!(cat_html.contains("property=\"og:url\""));
    assert!(cat_html.contains("property=\"og:image\""));
    assert!(cat_html.contains(&mascot_tok));
    assert!(cat_html.contains("content=\"summary_large_image\""));
    assert!(cat_html.contains(&format!("/media/{mascot_tok}")));

    Ok(())
}
