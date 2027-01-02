use app::actions::categories::validate_whatsapp_group_url;
use app::actions::documents::{
    find_participant_document_for_download, load_participant_documents_grouped,
};
use app::actions::events::wib_date;
use app::actions::submissions::{
    SubmissionError, SubmissionFileUpload, UpsertSubmissionInput, sniff_submission_mime,
    upsert_submission_for_participant, validate_external_url,
};
use app::models::{
    Category, Event, EventDocument, MediaFile, Organization, Participant, Registration,
};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const TINY_PDF: &[u8] = b"%PDF-1.4\n1 0 obj <<>> endobj\ntrailer <<>>\n%%EOF\n";
const TINY_ZIP: &[u8] = &[b'P', b'K', 0x03, 0x04, 0x14, 0x00, 0x00, 0x00];
const TINY_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, b'c',
];

#[test]
fn validate_whatsapp_group_url_and_submission_mime_and_url() {
    assert!(validate_whatsapp_group_url("https://chat.whatsapp.com/AbCdEf12345"));
    assert!(validate_whatsapp_group_url("https://wa.me/6281234567890"));
    assert!(!validate_whatsapp_group_url("http://chat.whatsapp.com/AbCdEf"));
    assert!(!validate_whatsapp_group_url("javascript:alert(1)"));
    assert!(!validate_whatsapp_group_url("https://chat.whatsapp.com/with space"));

    assert!(validate_external_url("https://github.com/tim/repo"));
    assert!(validate_external_url("http://example.com/demo"));
    assert!(!validate_external_url("javascript:alert(1)"));
    assert!(!validate_external_url("data:text/html,hi"));
    assert!(!validate_external_url("https://example.com/has space"));

    assert_eq!(sniff_submission_mime(TINY_PDF), Some(("application/pdf", "pdf")));
    assert_eq!(sniff_submission_mime(TINY_ZIP), Some(("application/zip", "zip")));
    assert_eq!(sniff_submission_mime(TINY_PNG), Some(("image/png", "png")));
    assert_eq!(sniff_submission_mime(b"<html>bad</html>"), None);
    assert_eq!(sniff_submission_mime(b"<svg></svg>"), None);
}

#[laravel::test]
async fn upsert_submission_enforces_lunas_deadline_null_locked_and_cleans_replaced_file(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Sub 4B",
            slug: "org-sub-4b",
        })
        .await?;
        let now = laravel::now().timestamp();
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "sub4b",
            judul: "Sub 4B Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
            tanggal_mulai: Some(wib_date(now - 24.hours())),
            tanggal_selesai: Some(wib_date(now + (10 * 24).hours())),
            original_end_date: Some(wib_date(now + (10 * 24).hours())),
        })
        .await?;
        let pt = create!(Participant {
            event_id: ev.id,
            email: "sub@test.id",
            nama: "Tim Sub",
        })
        .await?;
        let cat_open = create!(Category {
            event_id: ev.id,
            nama: "Lomba Open",
            slug: Some("lomba-open".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 10,
            tenggat_karya: Some((laravel::now() + 24.hours()).timestamp()),
        })
        .await?;
        let cat_no_karya = create!(Category {
            event_id: ev.id,
            nama: "Seminar",
            slug: Some("seminar".to_owned()),
            jenis: "individu",
            harga: 0,
            kuota: 10,
            tenggat_karya: None,
        })
        .await?;
        let cat_past = create!(Category {
            event_id: ev.id,
            nama: "Lomba Tutup",
            slug: Some("lomba-tutup".to_owned()),
            jenis: "individu",
            harga: 50_000,
            kuota: 10,
            tenggat_karya: Some((laravel::now() - 1.hours()).timestamp()),
        })
        .await?;

        let r_unpaid = create!(Registration {
            event_id: ev.id,
            category_id: cat_open.id,
            participant_id: Some(pt.id),
            idempotency_key: "sub-unpaid",
            nama: "Tim Sub",
            email: "sub@test.id",
            status: "menunggu_bayar",
            harga_saat_daftar: 50_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        let r_no_karya = create!(Registration {
            event_id: ev.id,
            category_id: cat_no_karya.id,
            participant_id: Some(pt.id),
            idempotency_key: "sub-nokarya",
            nama: "Tim Sub",
            email: "sub@test.id",
            status: "lunas",
            harga_saat_daftar: 0,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        let r_past = create!(Registration {
            event_id: ev.id,
            category_id: cat_past.id,
            participant_id: Some(pt.id),
            idempotency_key: "sub-past",
            nama: "Tim Sub",
            email: "sub@test.id",
            status: "lunas",
            harga_saat_daftar: 50_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        let r_ok = create!(Registration {
            event_id: ev.id,
            category_id: cat_open.id,
            participant_id: Some(pt.id),
            idempotency_key: "sub-ok",
            nama: "Tim Sub",
            email: "sub@test.id",
            status: "lunas",
            harga_saat_daftar: 50_000,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;

        // 1. Non-lunas -> Forbidden.
        let res_unpaid = upsert_submission_for_participant(UpsertSubmissionInput {
            event_id: ev.id,
            participant_id: pt.id,
            registration_id: r_unpaid.id,
            judul: "Belum Lunas".to_owned(),
            deskripsi: None,
            tautan_eksternal: Some("https://github.com/a/b".to_owned()),
            file: None,
        })
        .await;
        assert!(matches!(res_unpaid, Err(SubmissionError::Forbidden(_))));

        // 2. tenggat_karya IS NULL -> Conflict.
        let res_null = upsert_submission_for_participant(UpsertSubmissionInput {
            event_id: ev.id,
            participant_id: pt.id,
            registration_id: r_no_karya.id,
            judul: "Seminar Karya".to_owned(),
            deskripsi: None,
            tautan_eksternal: Some("https://github.com/a/b".to_owned()),
            file: None,
        })
        .await;
        assert!(matches!(res_null, Err(SubmissionError::Conflict(_))));

        // 3. Past deadline -> Conflict.
        let res_past = upsert_submission_for_participant(UpsertSubmissionInput {
            event_id: ev.id,
            participant_id: pt.id,
            registration_id: r_past.id,
            judul: "Telat".to_owned(),
            deskripsi: None,
            tautan_eksternal: Some("https://github.com/a/b".to_owned()),
            file: None,
        })
        .await;
        assert!(matches!(res_past, Err(SubmissionError::Conflict(_))));

        // 4. First valid upload with PDF.
        let sub1 = upsert_submission_for_participant(UpsertSubmissionInput {
            event_id: ev.id,
            participant_id: pt.id,
            registration_id: r_ok.id,
            judul: "Proposal v1".to_owned(),
            deskripsi: Some("Versi awal".to_owned()),
            tautan_eksternal: Some("https://github.com/tim/v1".to_owned()),
            file: Some(SubmissionFileUpload {
                original_name: "proposal.pdf".to_owned(),
                bytes: TINY_PDF.to_vec(),
            }),
        })
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        let old_path = sub1.berkas_path.clone().expect("pdf saved");
        assert!(storage::exists(&old_path).await?);

        // 5. Failed validation on update must keep old file intact.
        let bad_upd = upsert_submission_for_participant(UpsertSubmissionInput {
            event_id: ev.id,
            participant_id: pt.id,
            registration_id: r_ok.id,
            judul: "Proposal bad".to_owned(),
            deskripsi: None,
            tautan_eksternal: Some("javascript:alert(1)".to_owned()),
            file: Some(SubmissionFileUpload {
                original_name: "new.zip".to_owned(),
                bytes: TINY_ZIP.to_vec(),
            }),
        })
        .await;
        assert!(matches!(bad_upd, Err(SubmissionError::Validation(_, _))));
        assert!(storage::exists(&old_path).await?);

        // 6. Valid replacement with ZIP deletes old PDF.
        let sub2 = upsert_submission_for_participant(UpsertSubmissionInput {
            event_id: ev.id,
            participant_id: pt.id,
            registration_id: r_ok.id,
            judul: "Proposal v2".to_owned(),
            deskripsi: None,
            tautan_eksternal: Some("https://github.com/tim/v2".to_owned()),
            file: Some(SubmissionFileUpload {
                original_name: "source.zip".to_owned(),
                bytes: TINY_ZIP.to_vec(),
            }),
        })
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        let new_path = sub2.berkas_path.clone().expect("zip saved");
        assert_ne!(old_path, new_path);
        assert!(storage::exists(&new_path).await?);
        assert!(!storage::exists(&old_path).await?, "old file must be cleaned up after replacement");

        let _ = storage::delete(&new_path).await;
        Ok(())
    })
    .await
}

#[laravel::test]
async fn participant_documents_loader_returns_only_private_peserta_docs(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Doc 4B",
            slug: "org-doc-4b",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "doc4b",
            judul: "Doc 4B Fest",
            status: "terbit",
            mode_akses_peserta: "dengan_akun",
        })
        .await?;
        let mf_pub = create!(MediaFile {
            organization_id: org.id,
            path: "media/pub.pdf",
            original_name: "pub.pdf",
            mime_type: "application/pdf",
            size_bytes: 100,
            is_public: true,
            public_token: "pub_tok_doc4b_1234567890",
        })
        .await?;
        let mf_priv = create!(MediaFile {
            organization_id: org.id,
            path: "docs/priv.pdf",
            original_name: "priv.pdf",
            mime_type: "application/pdf",
            size_bytes: 200,
            is_public: false,
            public_token: "priv_tok_doc4b_1234567890",
        })
        .await?;
        create!(EventDocument {
            event_id: ev.id,
            media_file_id: mf_pub.id,
            group_key: "rulebook",
            judul: "Rulebook Umum",
            versi: 1,
            akses: "umum",
        })
        .await?;
        let priv_doc = create!(EventDocument {
            event_id: ev.id,
            media_file_id: mf_priv.id,
            group_key: "tm",
            judul: "Tautan TM",
            versi: 1,
            akses: "peserta",
        })
        .await?;

        let groups = load_participant_documents_grouped(ev.id, org.id).await?;
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, "tm");
        assert_eq!(groups[0].1[0].judul, "Tautan TM");

        assert!(find_participant_document_for_download(ev.id, org.id, priv_doc.id).await?.is_some());
        Ok(())
    })
    .await
}
