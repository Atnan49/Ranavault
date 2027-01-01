use app::actions::media::{MAX_IMAGE_BYTES, MediaError, sniff_image_mime, store_event_media};
use app::models::{Event, EventBranding, Organization, OrganizationMember, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];

#[test]
fn sniff_image_mime_accepts_png_jpeg_webp_and_rejects_svg_or_html() {
    assert_eq!(sniff_image_mime(TINY_PNG), Some(("image/png", "png")));
    assert_eq!(
        sniff_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]),
        Some(("image/jpeg", "jpg"))
    );
    assert_eq!(
        sniff_image_mime(b"RIFF\x12\x00\x00\x00WEBP"),
        Some(("image/webp", "webp"))
    );
    assert_eq!(sniff_image_mime(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>"), None);
    assert_eq!(sniff_image_mime(b"<!DOCTYPE html><html><script>alert(1)</script></html>"), None);
}

#[laravel::test]
async fn store_event_media_enforces_size_and_magic_bytes(app: Application) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Media",
            slug: "org-media-upload",
        })
        .await?;

        let svg = store_event_media(org.id, "evil.png", b"<svg onload=alert(1)>", true).await;
        assert!(matches!(svg, Err(MediaError::UnsupportedFormat)));

        let mut too_big = TINY_PNG.to_vec();
        too_big.resize(MAX_IMAGE_BYTES + 1, 0);
        let big = store_event_media(org.id, "big.png", &too_big, true).await;
        assert!(matches!(big, Err(MediaError::TooLarge)));

        let empty = store_event_media(org.id, "empty.png", &[], true).await;
        assert!(matches!(empty, Err(MediaError::Empty)));

        let saved = store_event_media(org.id, "logo.png", TINY_PNG, true)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert!(saved.public_token.len() >= 32);
        assert_eq!(saved.mime_type, "image/png");
        assert!(saved.is_public);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn media_serving_isolates_org_and_subdomain_and_blocks_private_qris(
    app: Application,
) -> laravel::Result<()> {
    let (user_a, user_b, logo_a_tok, qris_a_tok, logo_b_tok) = app
        .scope(async || {
            let user_a = create!(User::factory() {
                name: "Owner A",
                email: "media-a@kampus.test",
            })
            .await?;
            let user_b = create!(User::factory() {
                name: "Owner B",
                email: "media-b@kampus.test",
            })
            .await?;
            let org_a = create!(Organization {
                nama: "Org A",
                slug: "media-org-a",
            })
            .await?;
            let org_b = create!(Organization {
                nama: "Org B",
                slug: "media-org-b",
            })
            .await?;
            create!(OrganizationMember {
                organization_id: org_a.id,
                user_id: user_a.id,
                peran: "pemilik",
            })
            .await?;
            create!(OrganizationMember {
                organization_id: org_b.id,
                user_id: user_b.id,
                peran: "pemilik",
            })
            .await?;

            let event_a = create!(Event {
                organization_id: org_a.id,
                subdomain: "medeventa",
                judul: "Event Media A",
                status: "terbit",
            })
            .await?;
            let event_b = create!(Event {
                organization_id: org_b.id,
                subdomain: "medeventb",
                judul: "Event Media B",
                status: "terbit",
            })
            .await?;

            let logo_a = store_event_media(org_a.id, "logo-a.png", TINY_PNG, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let qris_a = store_event_media(org_a.id, "qris-a.png", TINY_PNG, false)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
            let logo_b = store_event_media(org_b.id, "logo-b.png", TINY_PNG, true)
                .await
                .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            create!(EventBranding {
                event_id: event_a.id,
                template_slug: "lomba",
                logo_media_id: Some(logo_a.id),
            })
            .await?;
            create!(EventBranding {
                event_id: event_b.id,
                template_slug: "seminar",
                logo_media_id: Some(logo_b.id),
            })
            .await?;

            let qris_id = qris_a.id as i64;
            let event_a_id = event_a.id as i64;
            laravel::db::query!(
                "UPDATE events SET qris_media_id = {qris_id} WHERE id = {event_a_id}"
            )
            .update()
            .await?;

            Ok::<_, laravel::Error>((
                user_a,
                user_b,
                logo_a.public_token,
                qris_a.public_token,
                logo_b.public_token,
            ))
        })
        .await?;

    // Cross-subdomain media must return 404.
    app.get(&format!("/media/{logo_b_tok}"))
        .header("host", "medeventa.ranavault.test")
        .await
        .assert_not_found();

    // Private QRIS must return 404 on its own public subdomain.
    app.get(&format!("/media/{qris_a_tok}"))
        .header("host", "medeventa.ranavault.test")
        .await
        .assert_not_found();

    // Attached public logo returns 200 with safe headers.
    let ok_portal = app
        .get(&format!("/media/{logo_a_tok}"))
        .header("host", "medeventa.ranavault.test")
        .await;
    ok_portal.assert_ok();
    ok_portal.assert_header("content-type", "image/png");
    ok_portal.assert_header("x-content-type-options", "nosniff");
    ok_portal.assert_header("cache-control", "public, max-age=86400");

    // APP_DOMAIN requires auth and org membership.
    let guest_res = app
        .get(&format!("/media/{qris_a_tok}"))
        .header("host", "ranavault.test")
        .await;
    assert!(
        guest_res.status() == 302 || guest_res.status() == 401,
        "guest must not read private media, got {}",
        guest_res.status()
    );

    let other_org_res = app
        .get(&format!("/media/{qris_a_tok}"))
        .acting_as(&user_b)
        .header("host", "ranavault.test")
        .await;
    assert!(
        other_org_res.status() == 403 || other_org_res.status() == 404,
        "other org must not read org A media, got {}",
        other_org_res.status()
    );

    let own_res = app
        .get(&format!("/media/{qris_a_tok}"))
        .acting_as(&user_a)
        .header("host", "ranavault.test")
        .await;
    own_res.assert_ok();
    own_res.assert_header("content-type", "image/png");
    own_res.assert_header("x-content-type-options", "nosniff");
    own_res.assert_header("cache-control", "private, max-age=300");

    Ok(())
}
