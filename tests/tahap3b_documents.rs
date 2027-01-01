use app::actions::documents::{
    DocumentError, archive_document, create_document_version, normalize_group_key,
};
use app::actions::media::{
    MAX_DOCUMENT_BYTES, MediaError, sanitize_title_slug, sniff_document_mime, store_event_document,
};
use app::models::{Event, Organization, OrganizationMember, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const TINY_PDF: &[u8] = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n";

#[test]
fn sniff_document_mime_and_group_key_normalization() {
    assert_eq!(sniff_document_mime(TINY_PDF), Some(("application/pdf", "pdf")));
    assert_eq!(sniff_document_mime(b"<svg></svg>"), None);
    assert_eq!(sniff_document_mime(b"<html>bad</html>"), None);
    assert_eq!(sniff_document_mime(b"PK\x03\x04zipfile"), None);

    assert_eq!(normalize_group_key(Some("  Rulebook Utama!  "), "Fallback"), "rulebook-utama");
    assert_eq!(normalize_group_key(None, "Juknis Lomba 2027"), "juknis-lomba-2027");
    assert_eq!(sanitize_title_slug("Rulebook v1.2"), "Rulebook-v1.2");
}

#[laravel::test]
async fn store_event_document_enforces_10mb_and_magic_bytes(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Doc",
            slug: "org-doc-3b",
        })
        .await?;

        let svg = store_event_document(org.id, "evil.pdf", b"<svg onload=alert(1)>", true).await;
        assert!(matches!(svg, Err(MediaError::UnsupportedFormat)));

        let mut too_big = TINY_PDF.to_vec();
        too_big.resize(MAX_DOCUMENT_BYTES + 1, b'0');
        let big = store_event_document(org.id, "big.pdf", &too_big, true).await;
        assert!(matches!(big, Err(MediaError::TooLarge)));

        let saved = store_event_document(org.id, "jahat.html", TINY_PDF, false)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(saved.mime_type, "application/pdf");
        assert!(!saved.is_public);
        assert!(saved.path.starts_with("documents/"));
        assert!(saved.path.ends_with(".pdf"));
        Ok(())
    })
    .await
}

#[laravel::test]
async fn document_versioning_akses_lock_and_private_app_download(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, verifier_a, owner_b, ev_a_id, peserta_doc_id, peserta_tok) = app
        .scope(async || {
            let now = laravel::now();
            let owner_a = create!(User::factory() {
                name: "Owner Doc A",
                email: "doc-owner-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let verifier_a = create!(User::factory() {
                name: "Verif Doc A",
                email: "doc-verif-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let owner_b = create!(User::factory() {
                name: "Owner Doc B",
                email: "doc-owner-b@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let org_a = create!(Organization { nama: "Org Doc A", slug: "doc-org-a" }).await?;
            let org_b = create!(Organization { nama: "Org Doc B", slug: "doc-org-b" }).await?;
            create!(OrganizationMember {
                organization_id: org_a.id,
                user_id: owner_a.id,
                peran: "pemilik",
            })
            .await?;
            create!(OrganizationMember {
                organization_id: org_a.id,
                user_id: verifier_a.id,
                peran: "verifikator",
            })
            .await?;
            create!(OrganizationMember {
                organization_id: org_b.id,
                user_id: owner_b.id,
                peran: "pemilik",
            })
            .await?;

            let ev_a = create!(Event {
                organization_id: org_a.id,
                subdomain: "doc3ba",
                judul: "Doc Event A",
                status: "terbit",
            })
            .await?;

            // Upload v1 (umum), archive it, upload same group_key -> must become v2 (no UNIQUE clash).
            let m1 = store_event_document(org_a.id, "rule-v1.pdf", TINY_PDF, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let d1 = create_document_version(
                org_a.id,
                ev_a.id,
                owner_a.id,
                "Rulebook Utama",
                Some("rulebook"),
                "umum",
                m1.id,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            assert_eq!(d1.versi, 1);

            archive_document(org_a.id, ev_a.id, d1.id, owner_a.id)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            let m2 = store_event_document(org_a.id, "rule-v2.pdf", TINY_PDF, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let d2 = create_document_version(
                org_a.id,
                ev_a.id,
                owner_a.id,
                "Rulebook Revisi",
                Some("rulebook"),
                "umum",
                m2.id,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            assert_eq!(d2.versi, 2);

            // Changing akses on existing group_key must fail validation.
            let m3 = store_event_document(org_a.id, "rule-v3.pdf", TINY_PDF, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let mismatch = create_document_version(
                org_a.id,
                ev_a.id,
                owner_a.id,
                "Rulebook Rahasia",
                Some("rulebook"),
                "peserta",
                m3.id,
            )
            .await;
            assert!(matches!(mismatch, Err(DocumentError::Validation(_, _))));

            // Create valid peserta-only document with deceptive client name `.html`.
            let mp = store_event_document(org_a.id, "jahat.html", TINY_PDF, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let dp = create_document_version(
                org_a.id,
                ev_a.id,
                owner_a.id,
                "Panduan Peserta",
                Some("panduan-peserta"),
                "peserta",
                mp.id,
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            Ok::<_, laravel::Error>((owner_a, verifier_a, owner_b, ev_a.id, dp.id, mp.public_token))
        })
        .await?;

    // Owner can download peserta document with safe attachment headers and magic-byte `.pdf` extension.
    let ok_res = app
        .get(&format!("/dashboard/event/{ev_a_id}/dokumen/{peserta_doc_id}/unduh"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    ok_res.assert_ok();
    ok_res.assert_header("content-type", "application/pdf");
    ok_res.assert_header("x-content-type-options", "nosniff");
    ok_res.assert_header("cache-control", "private, no-store");
    let cd = ok_res.header("content-disposition").unwrap_or("");
    assert!(cd.starts_with("attachment;"));
    assert!(cd.contains(".pdf"));
    assert!(!cd.contains(".html"));

    // Verifikator gets 403 on private doc route and 404 on APP_DOMAIN /media/{token} (no bypass!).
    app.get(&format!("/dashboard/event/{ev_a_id}/dokumen/{peserta_doc_id}/unduh"))
        .acting_as(&verifier_a)
        .header("host", "ranavault.test")
        .await
        .assert_forbidden();

    app.get(&format!("/media/{peserta_tok}"))
        .acting_as(&verifier_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    app.get(&format!("/media/{peserta_tok}"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    app.get(&format!("/dashboard/event/{ev_a_id}/dokumen/{peserta_doc_id}/unduh"))
        .acting_as(&owner_b)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    Ok(())
}
