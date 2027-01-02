use app::actions::form_fields::{
    FormFieldError, FormFieldInput, MAX_ACTIVE_FILE_UPLOAD_FIELDS, archive_form_field,
    create_form_field, update_form_field,
};
use app::config::MailSenders;
use app::jobs::{SendPaymentDecisionEmail, SendRegistrationConfirmation, resolve_event_mail_from};
use app::models::{Category, Event, EventSection, Organization, Payment, Registration};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn form_fields_cap_active_file_uploads_at_three_and_allows_after_archiving(
    app: Application,
) -> laravel::Result<()> {
    assert_eq!(MAX_ACTIVE_FILE_UPLOAD_FIELDS, 3);
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Cap 4A",
            slug: "org-cap-4a",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "cap4a",
            judul: "Cap 4A",
            status: "draf",
        })
        .await?;

        let f1 = create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "KTM 1".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: true,
                opsi_json: json!([]),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Surat Orisinalitas".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: false,
                opsi_json: json!([]),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Twibbon".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: false,
                opsi_json: json!([]),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;

        let fourth = create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Bukti 4".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: false,
                opsi_json: json!([]),
            },
        )
        .await;
        assert!(matches!(fourth, Err(FormFieldError::Validation("jenis", _))));

        // Updating an existing text field into unggah_berkas must also be blocked when 3 active exist.
        let txt = create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Catatan".to_owned(),
                jenis: "teks_pendek".to_owned(),
                wajib: false,
                opsi_json: json!([]),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        let promote = update_form_field(
            org.id,
            ev.id,
            txt.id,
            FormFieldInput {
                label: "Catatan".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: false,
                opsi_json: json!([]),
            },
        )
        .await;
        assert!(matches!(promote, Err(FormFieldError::Validation("jenis", _))));

        // Updating label on an existing unggah_berkas field stays allowed.
        let edited = update_form_field(
            org.id,
            ev.id,
            f1.id,
            FormFieldInput {
                label: "KTM Seluruh Anggota".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: true,
                opsi_json: json!([]),
            },
        )
        .await
        .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        assert_eq!(edited.label, "KTM Seluruh Anggota");

        // Archiving one frees a slot.
        archive_form_field(org.id, ev.id, f1.id)
            .await
            .map_err(|e| laravel::Error::msg(format!("{e:?}")))?;
        let replacement = create_form_field(
            org.id,
            ev.id,
            FormFieldInput {
                label: "Pengganti KTM".to_owned(),
                jenis: "unggah_berkas".to_owned(),
                wajib: true,
                opsi_json: json!([]),
            },
        )
        .await;
        assert!(replacement.is_ok());

        Ok(())
    })
    .await
}

#[laravel::test]
async fn mail_senders_fallback_and_header_sanitization(app: Application) -> laravel::Result<()> {
    let empty = MailSenders {
        from_info: Some("   ".to_owned()),
        from_support: None,
        from_help: Some("".to_owned()),
    };
    assert_eq!(empty.info_email("fallback@ranavault.test"), "fallback@ranavault.test");
    assert_eq!(empty.support_email("fallback@ranavault.test"), "fallback@ranavault.test");
    assert_eq!(empty.help_email("fallback@ranavault.test"), "fallback@ranavault.test");

    let custom = MailSenders {
        from_info: Some(" noreply@info.ranavault.com ".to_owned()),
        from_support: Some("noreply@support.ranavault.com".to_owned()),
        from_help: Some("noreply@help.ranavault.com".to_owned()),
    };
    assert_eq!(custom.info_email("fallback@ranavault.test"), "noreply@info.ranavault.com");
    assert_eq!(custom.support_email("fallback@ranavault.test"), "noreply@support.ranavault.com");
    assert_eq!(custom.help_email("fallback@ranavault.test"), "noreply@help.ranavault.com");

    app.scope(async || {
        let (_email, display) = resolve_event_mail_from("Hackathon\r\nBcc: evil@x.com");
        assert!(!display.contains('\r') && !display.contains('\n'));
        assert!(display.contains("via Ranavault"));
        Ok(())
    })
    .await
}

#[laravel::test]
async fn registration_confirmation_and_payment_decision_jobs_build_and_send(
    app: Application,
) -> laravel::Result<()> {
    app.scope(async || {
        let org = create!(Organization {
            nama: "Org Mail 4A",
            slug: "org-mail-4a",
        })
        .await?;
        let ev = create!(Event {
            organization_id: org.id,
            subdomain: "mail4a",
            judul: "Mail Fest\r\n2027",
            status: "terbit",
        })
        .await?;
        create!(EventSection {
            event_id: ev.id,
            jenis: "kontak",
            isi_json: json!({ "email": "panitia@kampus.ac.id" }),
            urutan: 1,
            tampil: true,
        })
        .await?;
        let cat = create!(Category {
            event_id: ev.id,
            nama: "UI/UX",
            harga: 75_000,
            kuota: 10,
        })
        .await?;
        let reg = create!(Registration {
            event_id: ev.id,
            category_id: cat.id,
            idempotency_key: "mail-idem-1",
            nomor_pendaftaran: Some("ML-2027-010".to_owned()),
            status_token: Some("tok_mail_4a_abcdefghijklmnopqrstuvwxyz1234".to_owned()),
            nama: "Nabila Sari",
            email: "nabila@example.test",
            status: "menunggu_bayar",
            harga_saat_daftar: 75_000,
            kode_unik: 117,
            persetujuan_data: true,
            kedaluwarsa_pada: laravel::now() + 24.hours(),
        })
        .await?;
        let pay = create!(Payment {
            registration_id: reg.id,
            berkas_bukti: "proofs/mail.png",
            mime_type: "image/png",
            metode: "transfer_bank",
            jumlah: 75_117,
            status: "ditolak",
            alasan_tolak: Some("Nominal kurang Rp117.".to_owned()),
        })
        .await?;

        SendRegistrationConfirmation {
            registration_id: reg.id,
        }
        .handle()
        .await?;
        SendPaymentDecisionEmail {
            payment_id: pay.id,
            approved: true,
        }
        .handle()
        .await?;
        SendPaymentDecisionEmail {
            payment_id: pay.id,
            approved: false,
        }
        .handle()
        .await?;

        Ok(())
    })
    .await
}
