use laravel::db;
use laravel::http::{Json, Response, StatusCode, header};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::ToSpan;
use laravel::url;
use serde_json::json;

use super::resolve_portal_event;
use crate::actions::events::EventPhase;
use crate::models::{Payment, Registration};

const MAX_PROOF_BYTES: usize = 5 * 1024 * 1024;

fn sniff_allowed_mime(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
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

pub async fn store(
    Params((subdomain, registration_id)): Params<(String, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if !matches!(phase, EventPhase::Open | EventPhase::GraceReadOnly) {
        return Ok(Response::new(Json(json!({
            "message": "Event sudah selesai dan tidak lagi menerima bukti pembayaran."
        })))
        .with_status(StatusCode::CONFLICT));
    }
    let registration = Registration::first_where(
        Registration::id.eq(registration_id) & Registration::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;

    let now_check = laravel::now().timestamp();
    if registration.status != "menunggu_bayar"
        || registration.kuota_dilepas_pada.is_some()
        || registration.kedaluwarsa_pada <= now_check
    {
        return Ok(Response::new(Json(json!({
            "message": "Pendaftaran sudah kedaluwarsa atau tidak lagi menerima bukti pembayaran."
        })))
        .with_status(StatusCode::CONFLICT));
    }

    let body = request.content().map_or(&[][..], |v| v);
    if body.is_empty() || body.len() > MAX_PROOF_BYTES {
        return Ok(Response::new(Json(json!({
            "message": "Ukuran berkas bukti bayar harus antara 1 byte hingga 5 MB."
        })))
        .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }

    let Some((mime_type, ext)) = sniff_allowed_mime(body) else {
        return Ok(Response::new(Json(json!({
            "message": "Format berkas tidak didukung. Gunakan PDF, PNG, JPG, atau WebP."
        })))
        .with_status(StatusCode::UNPROCESSABLE_ENTITY));
    };

    let now = laravel::now();
    let storage_path = format!(
        "proofs/event-{}/reg-{}-{}.{ext}",
        event.id,
        registration.id,
        now.timestamp().as_millisecond()
    );

    storage::put(&storage_path, body).await?;

    let event_id = event.id;
    let reg_id = registration.id;
    let tx_result: laravel::Result<Option<u64>> = db::transaction(async |tx| {
        // Conditional update serializes strictly with release_expired_registrations under READ COMMITTED...
        let updated = db::query!(
            tx,
            "UPDATE registrations SET bukti_diunggah_pada = {now}, updated_at = {now} WHERE id = {reg_id} AND event_id = {event_id} AND status = 'menunggu_bayar' AND kuota_dilepas_pada IS NULL RETURNING id"
        )
        .select_one()
        .await?;

        if updated.is_none() {
            return Ok(None);
        }

        let inserted = db::query!(
            tx,
            "INSERT INTO payments (registration_id, berkas_bukti, mime_type, status, created_at, updated_at) VALUES ({reg_id}, {storage_path}, {mime_type}, 'menunggu_verifikasi', {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?;

        let payment_id: i64 = inserted
            .ok_or_else(|| laravel::Error::msg("payment insert returned no row"))?
            .try_get("id")?;

        Ok(Some(payment_id as u64))
    })
    .await;

    let payment_id = match tx_result {
        Ok(Some(id)) => id,
        Ok(None) => {
            let _ = storage::delete(&storage_path).await;
            return Ok(Response::new(Json(json!({
                "message": "Pendaftaran sudah kedaluwarsa atau tidak lagi menerima bukti pembayaran."
            })))
            .with_status(StatusCode::CONFLICT));
        }
        Err(err) => {
            let _ = storage::delete(&storage_path).await;
            return Err(err);
        }
    };

    let signed_url = url::temporary_signed_route(show, 15.minutes(), (&event.subdomain, payment_id))?;

    Ok(Response::new(Json(json!({
        "payment_id": payment_id,
        "mime_type": mime_type,
        "signed_url": signed_url,
    }))))
}

pub async fn show(
    Params((subdomain, payment_id)): Params<(String, u64)>,
) -> laravel::Result<Response> {
    let (event, _phase) = resolve_portal_event(&subdomain).await?;
    let payment = Payment::find_or_fail(payment_id).await?;
    let registration = Registration::find_or_fail(payment.registration_id).await?;

    if registration.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let bytes = storage::get(&payment.berkas_bukti).await?;

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, payment.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}
