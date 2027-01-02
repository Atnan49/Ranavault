use laravel::db;
use laravel::storage;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::actions::events::{EventPhase, compute_event_phase, load_org_event};
use crate::models::{Event, Payment, Registration};

pub const MAX_PROOF_BYTES: usize = 5 * 1024 * 1024;

pub fn sniff_allowed_mime(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

#[derive(Debug)]
pub enum PaymentActionError {
    NotFound,
    Conflict(String),
    Validation(&'static str, String),
    Database(String),
}

pub async fn submit_payment_proof_by_token(
    event_id: u64,
    status_token: &str,
    metode: &str,
    bytes: &[u8],
) -> Result<Payment, PaymentActionError> {
    let token = status_token.trim();
    if token.is_empty() {
        return Err(PaymentActionError::NotFound);
    }
    let metode_norm = match metode.trim().to_ascii_lowercase().as_str() {
        "qris" => "qris",
        "transfer_bank" | "" => "transfer_bank",
        _ => {
            return Err(PaymentActionError::Validation(
                "metode",
                "Metode pembayaran harus transfer_bank atau qris.".to_owned(),
            ));
        }
    };

    let event = Event::find(event_id)
        .await
        .map_err(|e| PaymentActionError::Database(e.to_string()))?
        .ok_or(PaymentActionError::NotFound)?;
    let phase = compute_event_phase(&event, laravel::now().timestamp());
    if !matches!(phase, EventPhase::Open | EventPhase::GraceReadOnly) {
        return Err(PaymentActionError::Conflict(
            "Event sudah selesai dan tidak lagi menerima bukti pembayaran.".to_owned(),
        ));
    }

    let reg = Registration::first_where(
        Registration::event_id.eq(event_id) & Registration::status_token.eq(Some(token.to_owned())),
    )
    .await
    .map_err(|e| PaymentActionError::Database(e.to_string()))?
    .ok_or(PaymentActionError::NotFound)?;

    if reg.status != "menunggu_bayar"
        || reg.kuota_dilepas_pada.is_some()
        || reg.kedaluwarsa_pada <= laravel::now().timestamp()
    {
        return Err(PaymentActionError::Conflict(
            "Pendaftaran sudah kedaluwarsa atau tidak lagi menerima bukti pembayaran.".to_owned(),
        ));
    }

    if bytes.is_empty() || bytes.len() > MAX_PROOF_BYTES {
        return Err(PaymentActionError::Validation(
            "bukti_transfer",
            "Ukuran berkas bukti bayar harus antara 1 byte hingga 5 MB.".to_owned(),
        ));
    }
    let Some((mime_type, ext)) = sniff_allowed_mime(bytes) else {
        return Err(PaymentActionError::Validation(
            "bukti_transfer",
            "Format berkas tidak didukung. Gunakan PDF, PNG, JPG, atau WebP.".to_owned(),
        ));
    };

    let now = laravel::now();
    let rand_part = laravel::str::random(8);
    let storage_path = format!(
        "proofs/event-{}/reg-{}-{}-{rand_part}.{ext}",
        event_id,
        reg.id,
        now.timestamp().as_millisecond()
    );
    storage::put(&storage_path, bytes)
        .await
        .map_err(|e| PaymentActionError::Database(e.to_string()))?;

    let eid = event_id as i64;
    let rid = reg.id as i64;
    let jumlah = reg.harga_saat_daftar + reg.kode_unik;
    let org_id = event.organization_id;

    let tx_result: laravel::Result<Option<u64>> = db::transaction(async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE registrations SET status = 'menunggu_verifikasi', bukti_diunggah_pada = {now}, updated_at = {now} WHERE id = {rid} AND event_id = {eid} AND status = 'menunggu_bayar' AND kuota_dilepas_pada IS NULL AND kedaluwarsa_pada > {now} RETURNING id"
        )
        .select_one()
        .await?;

        if updated.is_none() {
            return Ok(None);
        }

        let inserted = db::query!(
            tx,
            "INSERT INTO payments (registration_id, berkas_bukti, mime_type, metode, jumlah, status, created_at, updated_at) VALUES ({rid}, {storage_path}, {mime_type}, {metode_norm}, {jumlah}, 'menunggu_verifikasi', {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?;

        let payment_id: i64 = inserted
            .ok_or_else(|| laravel::Error::msg("payment insert returned no row"))?
            .try_get("id")?;

        record_activity_tx(
            tx,
            Some(org_id),
            None,
            "payment.proof_uploaded",
            "registration",
            Some(reg.id),
            "Bukti pembayaran diunggah peserta",
            json!({ "payment_id": payment_id, "metode": metode_norm, "jumlah": jumlah }),
        )
        .await?;

        Ok(Some(payment_id as u64))
    })
    .await;

    let payment_id = match tx_result {
        Ok(Some(id)) => id,
        Ok(None) => {
            let _ = storage::delete(&storage_path).await;
            return Err(PaymentActionError::Conflict(
                "Pendaftaran sudah kedaluwarsa atau tidak lagi menerima bukti pembayaran.".to_owned(),
            ));
        }
        Err(err) => {
            let _ = storage::delete(&storage_path).await;
            return Err(PaymentActionError::Database(err.to_string()));
        }
    };

    Payment::find(payment_id)
        .await
        .map_err(|e| PaymentActionError::Database(e.to_string()))?
        .ok_or(PaymentActionError::NotFound)
}

pub async fn approve_registration(
    org_id: u64,
    event_id: u64,
    registration_id: u64,
    actor_user_id: u64,
) -> Result<Registration, PaymentActionError> {
    let event = load_org_event(org_id, event_id)
        .await
        .map_err(|_| PaymentActionError::NotFound)?;
    if event.status == "diblokir" {
        return Err(PaymentActionError::Conflict(
            "Event sedang diblokir. Verifikasi pembayaran dikunci.".to_owned(),
        ));
    }

    let eid = event_id as i64;
    let rid = registration_id as i64;
    let actor = actor_user_id as i64;
    let now = laravel::now();

    let tx_outcome: laravel::Result<Result<Option<u64>, PaymentActionError>> =
        db::transaction(async |tx| {
            let locked = db::query!(
                tx,
                "SELECT id, status FROM registrations WHERE id = {rid} AND event_id = {eid} FOR UPDATE"
            )
            .select_one()
            .await?;
            let Some(row) = locked else {
                return Ok(Err(PaymentActionError::NotFound));
            };
            let status: String = row.try_get("status")?;
            if status != "menunggu_verifikasi" {
                return Ok(Err(PaymentActionError::Conflict(
                    "Hanya pendaftaran berstatus menunggu verifikasi yang dapat disetujui.".to_owned(),
                )));
            }

            db::query!(
                tx,
                "UPDATE registrations SET status = 'lunas', updated_at = {now} WHERE id = {rid} AND event_id = {eid}"
            )
            .update()
            .await?;

            let latest_pay = db::query!(
                tx,
                "SELECT id FROM payments WHERE registration_id = {rid} ORDER BY id DESC LIMIT 1 FOR UPDATE"
            )
            .select_one()
            .await?;
            let mut payment_id = None;
            if let Some(pr) = latest_pay {
                let pid: i64 = pr.try_get("id")?;
                db::query!(
                    tx,
                    "UPDATE payments SET status = 'disetujui', diperiksa_oleh = {actor}, diperiksa_pada = {now}, updated_at = {now} WHERE id = {pid}"
                )
                .update()
                .await?;
                payment_id = Some(pid as u64);
            }

            record_activity_tx(
                tx,
                Some(org_id),
                Some(actor_user_id),
                "payment.approved",
                "registration",
                Some(registration_id),
                "Pembayaran disetujui panitia",
                json!({ "payment_id": payment_id }),
            )
            .await?;

            Ok(Ok(payment_id))
        })
        .await;

    let payment_id = match tx_outcome {
        Ok(Ok(pid)) => pid,
        Ok(Err(e)) => return Err(e),
        Err(err) => return Err(PaymentActionError::Database(err.to_string())),
    };

    if let Some(pid) = payment_id {
        if let Err(err) = (crate::jobs::SendPaymentDecisionEmail {
            payment_id: pid,
            approved: true,
        })
        .dispatch()
        .await
        {
            tracing::warn!(
                registration_id,
                payment_id = pid,
                error = %err,
                "failed to dispatch payment approval email"
            );
        }
    }

    Registration::find(registration_id)
        .await
        .map_err(|e| PaymentActionError::Database(e.to_string()))?
        .ok_or(PaymentActionError::NotFound)
}

pub async fn reject_registration(
    org_id: u64,
    event_id: u64,
    registration_id: u64,
    actor_user_id: u64,
    alasan_tolak: &str,
) -> Result<Registration, PaymentActionError> {
    let reason = alasan_tolak.trim().to_owned();
    let len = reason.chars().count();
    if !(5..=500).contains(&len) {
        return Err(PaymentActionError::Validation(
            "alasan_tolak",
            "Alasan penolakan wajib diisi antara 5 hingga 500 karakter.".to_owned(),
        ));
    }

    let event = load_org_event(org_id, event_id)
        .await
        .map_err(|_| PaymentActionError::NotFound)?;
    if event.status == "diblokir" {
        return Err(PaymentActionError::Conflict(
            "Event sedang diblokir. Verifikasi pembayaran dikunci.".to_owned(),
        ));
    }

    let eid = event_id as i64;
    let rid = registration_id as i64;
    let actor = actor_user_id as i64;
    let now = laravel::now();

    let tx_outcome: laravel::Result<Result<Option<u64>, PaymentActionError>> =
        db::transaction(async |tx| {
            let locked = db::query!(
                tx,
                "SELECT id, category_id, status, kuota_dilepas_pada FROM registrations WHERE id = {rid} AND event_id = {eid} FOR UPDATE"
            )
            .select_one()
            .await?;
            let Some(row) = locked else {
                return Ok(Err(PaymentActionError::NotFound));
            };
            let status: String = row.try_get("status")?;
            let category_id: i64 = row.try_get("category_id")?;
            let already_released: Option<laravel::time::Timestamp> =
                row.try_get("kuota_dilepas_pada")?;
            if status != "menunggu_verifikasi" || already_released.is_some() {
                return Ok(Err(PaymentActionError::Conflict(
                    "Hanya pendaftaran berstatus menunggu verifikasi yang dapat ditolak.".to_owned(),
                )));
            }

            db::query!(
                tx,
                "UPDATE registrations SET status = 'ditolak', kuota_dilepas_pada = {now}, updated_at = {now} WHERE id = {rid} AND event_id = {eid}"
            )
            .update()
            .await?;

            db::query!(
                tx,
                "UPDATE categories SET terisi = GREATEST(terisi - 1, 0), updated_at = {now} WHERE id = {category_id}"
            )
            .update()
            .await?;

            let latest_pay = db::query!(
                tx,
                "SELECT id FROM payments WHERE registration_id = {rid} ORDER BY id DESC LIMIT 1 FOR UPDATE"
            )
            .select_one()
            .await?;
            let mut payment_id = None;
            if let Some(pr) = latest_pay {
                let pid: i64 = pr.try_get("id")?;
                db::query!(
                    tx,
                    "UPDATE payments SET status = 'ditolak', alasan_tolak = {reason}, diperiksa_oleh = {actor}, diperiksa_pada = {now}, updated_at = {now} WHERE id = {pid}"
                )
                .update()
                .await?;
                payment_id = Some(pid as u64);
            }

            record_activity_tx(
                tx,
                Some(org_id),
                Some(actor_user_id),
                "payment.rejected",
                "registration",
                Some(registration_id),
                "Pembayaran ditolak panitia dan kuota dilepas",
                json!({ "payment_id": payment_id }),
            )
            .await?;

            Ok(Ok(payment_id))
        })
        .await;

    let payment_id = match tx_outcome {
        Ok(Ok(pid)) => pid,
        Ok(Err(e)) => return Err(e),
        Err(err) => return Err(PaymentActionError::Database(err.to_string())),
    };

    if let Some(pid) = payment_id {
        if let Err(err) = (crate::jobs::SendPaymentDecisionEmail {
            payment_id: pid,
            approved: false,
        })
        .dispatch()
        .await
        {
            tracing::warn!(
                registration_id,
                payment_id = pid,
                error = %err,
                "failed to dispatch payment rejection email"
            );
        }
    }

    Registration::find(registration_id)
        .await
        .map_err(|e| PaymentActionError::Database(e.to_string()))?
        .ok_or(PaymentActionError::NotFound)
}

pub async fn cancel_registration(
    org_id: u64,
    event_id: u64,
    registration_id: u64,
    actor_user_id: u64,
) -> Result<Registration, PaymentActionError> {
    let event = load_org_event(org_id, event_id)
        .await
        .map_err(|_| PaymentActionError::NotFound)?;
    if event.status == "diblokir" {
        return Err(PaymentActionError::Conflict(
            "Event sedang diblokir. Pembatalan dikunci.".to_owned(),
        ));
    }

    let eid = event_id as i64;
    let rid = registration_id as i64;
    let now = laravel::now();

    let tx_outcome: laravel::Result<Result<(), PaymentActionError>> =
        db::transaction(async |tx| {
            let locked = db::query!(
                tx,
                "SELECT id, category_id, status, kuota_dilepas_pada FROM registrations WHERE id = {rid} AND event_id = {eid} FOR UPDATE"
            )
            .select_one()
            .await?;
            let Some(row) = locked else {
                return Ok(Err(PaymentActionError::NotFound));
            };
            let status: String = row.try_get("status")?;
            let category_id: i64 = row.try_get("category_id")?;
            let already_released: Option<laravel::time::Timestamp> =
                row.try_get("kuota_dilepas_pada")?;
            if status != "menunggu_bayar" || already_released.is_some() {
                return Ok(Err(PaymentActionError::Conflict(
                    "Hanya pendaftaran berstatus menunggu pembayaran yang dapat dibatalkan.".to_owned(),
                )));
            }

            db::query!(
                tx,
                "UPDATE registrations SET status = 'dibatalkan', kuota_dilepas_pada = {now}, updated_at = {now} WHERE id = {rid} AND event_id = {eid}"
            )
            .update()
            .await?;

            db::query!(
                tx,
                "UPDATE categories SET terisi = GREATEST(terisi - 1, 0), updated_at = {now} WHERE id = {category_id}"
            )
            .update()
            .await?;

            record_activity_tx(
                tx,
                Some(org_id),
                Some(actor_user_id),
                "registration.cancelled",
                "registration",
                Some(registration_id),
                "Pendaftaran dibatalkan manual dan kuota dilepas",
                json!({}),
            )
            .await?;

            Ok(Ok(()))
        })
        .await;

    match tx_outcome {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(e),
        Err(err) => return Err(PaymentActionError::Database(err.to_string())),
    }

    Registration::find(registration_id)
        .await
        .map_err(|e| PaymentActionError::Database(e.to_string()))?
        .ok_or(PaymentActionError::NotFound)
}
