use app::actions::announcements::{
    AnnouncementError, AnnouncementInput, claim_and_dispatch_announcement_email,
    count_announcement_recipients, create_announcement, sanitize_mail_header_text,
};
use app::jobs::SendAnnouncementEmails;
use app::models::{Announcement, Category, Event, EventSection, Organization, OrganizationMember, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[test]
fn sanitize_mail_header_text_strips_crlf_and_clamps() {
    let dirty = "Arkadia Fest\r\nBcc: evil@attacker.test\n\t2027";
    let clean = sanitize_mail_header_text(dirty, 80);
    assert!(!clean.contains('\r'));
    assert!(!clean.contains('\n'));
    assert!(clean.len() <= 80);
}

#[laravel::test]
async fn announcement_email_recipient_count_claim_idempotency_and_idor(
    app: Application,
) -> laravel::Result<()> {
    let (owner_a, owner_b, ev_a_id, draft_id, pub_id) = app
        .scope(async || {
            let now = laravel::now();
            let owner_a = create!(User::factory() {
                name: "Owner Ann A",
                email: "ann-owner-a@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let owner_b = create!(User::factory() {
                name: "Owner Ann B",
                email: "ann-owner-b@kampus.test",
                email_verified_at: Some(now.clone()),
            })
            .await?;
            let org_a = create!(Organization { nama: "Org Ann A", slug: "ann-org-a" }).await?;
            let org_b = create!(Organization { nama: "Org Ann B", slug: "ann-org-b" }).await?;
            create!(OrganizationMember {
                organization_id: org_a.id,
                user_id: owner_a.id,
                peran: "pemilik",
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
                subdomain: "ann3ba",
                judul: "Event Ann\r\nBcc: evil@bad.test",
                status: "terbit",
            })
            .await?;
            create!(EventSection {
                event_id: ev_a.id,
                jenis: "kontak",
                isi_json: json!({ "email": "not-an-email" }),
                urutan: 2,
                tampil: true,
            })
            .await?;
            let cat = create!(Category {
                event_id: ev_a.id,
                nama: "Umum",
                slug: Some("umum".to_owned()),
                harga: 0,
                kuota: 20,
            })
            .await?;

            let eid = ev_a.id as i64;
            let cid = cat.id as i64;
            // 2 unique active emails (1 duplicated with uppercase) + 1 expired + 1 released.
            db::query!(
                "INSERT INTO registrations (event_id, category_id, idempotency_key, nama, email, status, harga_saat_daftar, kedaluwarsa_pada, created_at, updated_at) VALUES
                 ({eid}, {cid}, 'ak1', 'A', 'Peserta1@Kampus.Test', 'menunggu_bayar', 0, NOW() + INTERVAL '1 day', NOW(), NOW()),
                 ({eid}, {cid}, 'ak2', 'A2', 'peserta1@kampus.test', 'menunggu_bayar', 0, NOW() + INTERVAL '1 day', NOW(), NOW()),
                 ({eid}, {cid}, 'ak3', 'B', 'peserta2@kampus.test', 'menunggu_bayar', 0, NOW() + INTERVAL '1 day', NOW(), NOW()),
                 ({eid}, {cid}, 'ak4', 'C', 'expired@kampus.test', 'kedaluwarsa', 0, NOW() - INTERVAL '1 day', NOW(), NOW())"
            )
            .statement()
            .await?;

            let recipient_count = count_announcement_recipients(ev_a.id).await?;
            assert_eq!(recipient_count, 2);

            let draft = create_announcement(
                org_a.id,
                ev_a.id,
                owner_a.id,
                AnnouncementInput {
                    judul: "Draf Awal".to_owned(),
                    isi: "Belum terbit.".to_owned(),
                    akses: "umum".to_owned(),
                    disematkan: false,
                    kirim_email: false,
                    terbitkan: false,
                },
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            let published = create_announcement(
                org_a.id,
                ev_a.id,
                owner_a.id,
                AnnouncementInput {
                    judul: "Jadwal Baru".to_owned(),
                    isi: "Technical meeting besok jam 09.00 WIB.".to_owned(),
                    akses: "umum".to_owned(),
                    disematkan: true,
                    kirim_email: true,
                    terbitkan: true,
                },
            )
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

            // Direct job handle must succeed cleanly even with dirty event title & invalid reply-to email.
            SendAnnouncementEmails {
                announcement_id: published.id,
            }
            .handle()
            .await?;

            Ok::<_, laravel::Error>((owner_a, owner_b, ev_a.id, draft.id, published.id))
        })
        .await?;

    // Draft email send rejected 422.
    let draft_res = app
        .post(&format!("/dashboard/event/{ev_a_id}/pengumuman/{draft_id}/kirim-email"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    assert_eq!(draft_res.status(), 422);

    // First send succeeds; second send returns 409 Conflict (idempotent).
    let first = app
        .post(&format!("/dashboard/event/{ev_a_id}/pengumuman/{pub_id}/kirim-email"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    assert!(first.status() == 200 || first.status() == 302);

    let second = app
        .post(&format!("/dashboard/event/{ev_a_id}/pengumuman/{pub_id}/kirim-email"))
        .acting_as(&owner_a)
        .header("host", "ranavault.test")
        .await;
    assert_eq!(second.status(), 409);

    // Cross-org IDOR rejected 404.
    app.post(&format!("/dashboard/event/{ev_a_id}/pengumuman/{pub_id}/arsipkan"))
        .acting_as(&owner_b)
        .header("host", "ranavault.test")
        .await
        .assert_not_found();

    // Direct action check returns Conflict on already-sent announcement.
    app.scope(async || {
        let ann = Announcement::find_or_fail(pub_id).await?;
        assert!(ann.email_dikirim_pada.is_some());
        let org_id = Event::find_or_fail(ev_a_id).await?.organization_id;
        let dup = claim_and_dispatch_announcement_email(
            org_id,
            ev_a_id,
            pub_id,
            owner_a.id,
        )
        .await;
        assert!(matches!(dup, Err(AnnouncementError::Conflict(_))));

        // Zero-recipient event must return Validation 422 without burning email_dikirim_pada.
        let empty_ev = create!(Event {
            organization_id: org_id,
            subdomain: "annempty3b",
            judul: "Event Kosong",
            status: "terbit",
        })
        .await?;
        let empty_ann = create_announcement(
            org_id,
            empty_ev.id,
            owner_a.id,
            AnnouncementInput {
                judul: "Belum Ada Peserta".to_owned(),
                isi: "Tunggu peserta mendaftar.".to_owned(),
                akses: "umum".to_owned(),
                disematkan: false,
                kirim_email: false,
                terbitkan: true,
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        let zero_err = claim_and_dispatch_announcement_email(
            org_id,
            empty_ev.id,
            empty_ann.id,
            owner_a.id,
        )
        .await;
        assert!(matches!(zero_err, Err(AnnouncementError::Validation("penerima", _))));
        let reloaded = Announcement::find_or_fail(empty_ann.id).await?;
        assert!(reloaded.email_dikirim_pada.is_none());
        Ok(())
    })
    .await
}
