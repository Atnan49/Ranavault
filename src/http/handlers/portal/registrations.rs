use laravel::http::{Json, Response, StatusCode};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::url;
use serde_json::json;

use super::resolve_event;
use crate::actions::registrations::{ReserveError, ReserveSeatInput, reserve_seat};

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(required, max_length(128))]
    pub idempotency_key: String,
    #[validate(required, max_length(120))]
    pub nama: String,
    #[validate(required, email, max_length(255))]
    pub email: String,
}

pub async fn store(
    Params((subdomain, category_id)): Params<(String, u64)>,
    Valid(input): Valid<RegisterInput>,
) -> laravel::Result<Response> {
    let event = resolve_event(&subdomain).await?;

    let ttl_hours = i64::from(match event.batas_bayar_jam {
        12 => 12,
        48 => 48,
        _ => 24,
    });
    let result = reserve_seat(ReserveSeatInput {
        event_id: event.id,
        category_id,
        idempotency_key: input.idempotency_key,
        nama: input.nama,
        email: input.email,
        ttl_minutes: ttl_hours * 60,
    })
    .await;

    match result {
        Ok(res) => {
            let status = if res.created {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            };
            let upload_url = url::temporary_signed_route(
                super::proofs::store,
                ttl_hours.hours(),
                (&event.subdomain, res.registration.id),
            )?;
            Ok(Response::new(Json(json!({
                "created": res.created,
                "upload_url": upload_url,
                "registration": {
                    "id": res.registration.id,
                    "event_id": res.registration.event_id,
                    "category_id": res.registration.category_id,
                    "status": res.registration.status,
                    "harga_saat_daftar": res.registration.harga_saat_daftar,
                }
            })))
            .with_status(status))
        }
        Err(ReserveError::NotFound) => Err(laravel::abort(404)),
        Err(ReserveError::QuotaFull) => Ok(Response::new(Json(json!({
            "message": "Kuota kategori sudah penuh."
        })))
        .with_status(StatusCode::CONFLICT)),
        Err(ReserveError::RegistrationClosed) => Ok(Response::new(Json(json!({
            "message": "Pendaftaran sedang ditutup."
        })))
        .with_status(StatusCode::CONFLICT)),
        Err(ReserveError::IdempotencyConflict) => Ok(Response::new(Json(json!({
            "message": "Kunci idempotensi sudah dipakai untuk kategori berbeda."
        })))
        .with_status(StatusCode::CONFLICT)),
        Err(ReserveError::Database(message)) => Err(laravel::Error::msg(message)),
    }
}
