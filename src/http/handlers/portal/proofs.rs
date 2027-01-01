use laravel::http::{Json, Response, StatusCode, header};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::ToSpan;
use laravel::url;
use serde_json::json;

use super::resolve_event;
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
    Params((_subdomain, registration_id)): Params<(String, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    let event = resolve_event(&request).await?;
    let mut registration = Registration::first_where(
        Registration::id.eq(registration_id) & Registration::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;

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

    storage::disk("local")?.put(&storage_path, body).await?;

    let payment = create!(Payment {
        registration_id: registration.id,
        berkas_bukti: &storage_path,
        mime_type,
    })
    .await?;

    update!(registration { bukti_diunggah_pada: Some(now) }).await?;

    let signed_url = url::temporary_signed_route(show, 15.minutes(), (&event.subdomain, payment.id))?;

    Ok(Response::new(Json(json!({
        "payment_id": payment.id,
        "mime_type": payment.mime_type,
        "signed_url": signed_url,
    }))))
}

pub async fn show(
    Params((_subdomain, payment_id)): Params<(String, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    let event = resolve_event(&request).await?;
    let payment = Payment::find_or_fail(payment_id).await?;
    let registration = Registration::find_or_fail(payment.registration_id).await?;

    if registration.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let bytes = storage::disk("local")?.get(&payment.berkas_bukti).await?;

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, payment.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}
