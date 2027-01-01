use app::actions::branding::{
    BrandingError, normalize_section_order, publish_branding, restore_branding_revision,
    save_branding_draft,
};
use app::actions::media::{find_portal_public_media, store_event_document, store_event_media};
use app::models::{
    Category, Event, EventBranding, EventBrandingRevision, Organization, OrganizationMember, User,
};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];
const TINY_PDF: &[u8] = b"%PDF-1.4\n%%EOF\n";

#[test]
fn normalize_section_order_deduplicates_filters_and_appends_missing() {
    let raw = json!(["pengumuman", "invalid", "kategori", "pengumuman"]);
    let order = normalize_section_order(Some(&raw));
    assert_eq!(
        order,
        vec!["pengumuman", "kategori", "linimasa", "dokumen", "faq", "kontak"]
    );
}

#[laravel::test]
async fn draft_media_isolation_revisions_validation_and_end_date_shortening(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, ev_a_id, ev_b_rev_id, bg_tok, doc_tok, qris_tok, mascot_b_tok, cat_a_id) = app
        .scope(async || {
            let now = laravel::now();
            let owner_a = create!(User::factory() {
                name: "Studio Owner A",
                email: "studio-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let org_a = create!(Organization { nama: "Org Studio A", slug: "studio-org-a" }).await?;
            let org_b = create!(Organization { nama: "Org Studio B", slug: "studio-org-b" }).await?;
            create!(OrganizationMember {
                organization_id: org_a.id,
                user_id: owner_a.id,
                peran: "pemilik",
            })
            .await?;

            let start = app::actions::events::wib_date(now.timestamp() + 24.hours());
            let end = app::actions::events::wib_date(now.timestamp() + (10 * 24).hours());
            let ev_a = create!(Event {
                organization_id: org_a.id,
                subdomain: "studio3ba",
                judul: "Studio Event A",
                status: "terbit",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
                original_end_date: Some(end),
            })
            .await?;
            create!(EventBranding {
                event_id: ev_a.id,
                template_slug: "lomba",
                nama_penyelenggara: Some("Org Studio A".to_owned()),
            })
            .await?;

            let ev_b = create!(Event {
                organization_id: org_b.id,
                subdomain: "studio3bb",
                judul: "Studio Event B",
                status: "terbit",
                tanggal_mulai: Some(start),
                tanggal_selesai: Some(end),
                original_end_date: Some(end),
            })
            .await?;
            create!(EventBranding {
                event_id: ev_b.id,
                template_slug: "seminar",
            })
            .await?;
            let rev_b = create!(EventBrandingRevision {
                event_id: ev_b.id,
                versi: 1,
                snapshot_json: json!({ "gaya_linimasa": "garis" }),
            })
            .await?;

            let bg_a = store_event_media(org_a.id, "bg.png", TINY_PNG, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let qris_a = store_event_media(org_a.id, "qris.png", TINY_PNG, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let doc_a = store_event_document(org_a.id, "rule.pdf", TINY_PDF, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let mascot_b = store_event_media(org_b.id, "mascot-b.png", TINY_PNG, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            let cat_a = create!(Category {
                event_id: ev_a.id,
                nama: "Desain",
                slug: Some("desain".to_owned()),
                harga: 50_000,
                kuota: 20,
                tutup_pada: Some(now.timestamp() + (8 * 24).hours()),
            })
            .await?;
            let _cat_b = create!(Category {
                event_id: ev_b.id,
                nama: "Web",
                slug: Some("web".to_owned()),
                harga: 50_000,
                kuota: 20,
                image_media_id: Some(mascot_b.id),
            })
            .await?;

            let eid = ev_a.id as i64;
            let qid = qris_a.id as i64;
            db::query!("UPDATE events SET qris_media_id = {qid} WHERE id = {eid}")
                .update()
                .await?;
            let did = doc_a.id as i64;
            db::query!(
                "INSERT INTO event_documents (event_id, media_file_id, group_key, judul, versi, akses, created_at, updated_at) VALUES ({eid}, {did}, 'rule', 'Rule', 1, 'umum', NOW(), NOW())"
            )
            .statement()
            .await?;

            // Save draft referencing bg_a -> MUST NOT be publicly served before publish!
            save_branding_draft(
                org_a.id,
                ev_a.id,
                json!({
                    "gaya_linimasa": "jalur",
                    "section_order_json": ["linimasa", "kategori", "dokumen", "pengumuman", "faq", "kontak"],
                    "section_styles_json": {
                        "kategori": { "tampil": true, "mode": "image", "media_token": bg_a.public_token }
                    },
                    "decorations_json": {},
                    "istilah_json": { "cta_label": "Gabung Lomba" }
                }),
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            assert!(find_portal_public_media("studio3ba", &bg_a.public_token).await?.is_none());
            assert!(find_portal_public_media("studio3ba", &doc_a.public_token).await?.is_none());
            assert!(find_portal_public_media("studio3ba", &qris_a.public_token).await?.is_none());
            assert!(find_portal_public_media("studio3ba", &mascot_b.public_token).await?.is_none());

            // Reject org B token, >2 decorations, unknown gradient preset.
            let bad_tok = save_branding_draft(
                org_a.id,
                ev_a.id,
                json!({
                    "section_styles_json": {
                        "kategori": { "mode": "image", "media_token": mascot_b.public_token }
                    }
                }),
            )
            .await;
            assert!(matches!(bad_tok, Err(BrandingError::Validation(_, _))));

            let bad_deco = save_branding_draft(
                org_a.id,
                ev_a.id,
                json!({
                    "decorations_json": {
                        "kategori": [
                            { "media_token": bg_a.public_token, "posisi": "kiri_atas", "gerak": "diam" },
                            { "media_token": bg_a.public_token, "posisi": "kanan_atas", "gerak": "diam" },
                            { "media_token": bg_a.public_token, "posisi": "kiri_bawah", "gerak": "diam" }
                        ]
                    }
                }),
            )
            .await;
            assert!(matches!(bad_deco, Err(BrandingError::Validation(_, _))));

            let bad_grad = save_branding_draft(
                org_a.id,
                ev_a.id,
                json!({
                    "section_styles_json": {
                        "kategori": { "mode": "gradient", "preset": "neon_palsu" }
                    }
                }),
            )
            .await;
            assert!(matches!(bad_grad, Err(BrandingError::Validation(_, _))));

            // Publish branding -> now bg_a MUST become publicly served on studio3ba!
            let rev1 = publish_branding(org_a.id, ev_a.id, owner_a.id)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            assert_eq!(rev1.versi, 1);
            assert!(find_portal_public_media("studio3ba", &bg_a.public_token).await?.is_some());

            // Restore revision only writes to draft_json (does not overwrite live columns).
            let restored = restore_branding_revision(org_a.id, ev_a.id, rev1.id).await;
            assert!(restored.is_ok());
            let b = EventBranding::first_where(EventBranding::event_id.eq(ev_a.id))
                .await?
                .expect("branding");
            assert!(b.draft_json.is_some());

            // Restore revision containing a cross-org media token must be rejected.
            let poisoned_rev = create!(EventBrandingRevision {
                event_id: ev_a.id,
                versi: 99,
                snapshot_json: json!({
                    "gaya_linimasa": "kartu",
                    "section_styles_json": {
                        "kategori": { "tampil": true, "mode": "image", "media_token": mascot_b.public_token }
                    }
                }),
            })
            .await?;
            let bad_restore = restore_branding_revision(org_a.id, ev_a.id, poisoned_rev.id).await;
            assert!(matches!(bad_restore, Err(BrandingError::Validation(_, _))));

            Ok::<_, laravel::Error>((
                owner_a,
                ev_a.id,
                rev_b.id,
                bg_a.public_token,
                doc_a.public_token,
                qris_a.public_token,
                mascot_b.public_token,
                cat_a.id,
            ))
        })
        .await?;

    // Portal HTTP media checks.
    app.get(&format!("/media/{bg_tok}"))
        .header("host", "studio3ba.ranavault.test")
        .await
        .assert_ok();
    app.get(&format!("/media/{doc_tok}"))
        .header("host", "studio3ba.ranavault.test")
        .await
        .assert_not_found();
    app.get(&format!("/media/{qris_tok}"))
        .header("host", "studio3ba.ranavault.test")
        .await
        .assert_not_found();
    app.get(&format!("/media/{mascot_b_tok}"))
        .header("host", "studio3ba.ranavault.test")
        .await
        .assert_not_found();

    // Cross-event revision restore returns 404.
    app.post(&format!("/dashboard/event/{ev_a_id}/tampilan/kembalikan/{ev_b_rev_id}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    // Shortening tanggal_selesai earlier than active category tutup_pada (+8d) returns 422.
    let too_early = app::actions::events::wib_date(laravel::now().timestamp() + (3 * 24).hours())
        .to_string();
    let short_settings = app
        .put(&format!("/dashboard/event/{ev_a_id}/pengaturan"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({ "tanggal_selesai": too_early }))
        .await;
    assert_eq!(short_settings.status(), 422);

    let short_basics = app
        .put(&format!("/dashboard/event/{ev_a_id}/buat/1"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .json(json!({
            "judul": "Studio Event A",
            "jenis": "lomba",
            "tanggal_selesai": too_early
        }))
        .await;
    assert_eq!(short_basics.status(), 422);

    let _ = cat_a_id;
    Ok(())
}
