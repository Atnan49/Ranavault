use laravel::auth::Authenticated;
use laravel::http::{HeaderMap, Json, Response, StatusCode};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::announcements::{
    AnnouncementError, AnnouncementInput, archive_announcement,
    claim_and_dispatch_announcement_email, create_announcement, update_announcement,
};
use crate::http::middleware::current_active_org;
use crate::models::{Announcement, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AnnouncementForm {
    #[validate(required, max_length(140))]
    pub judul: String,
    #[validate(required, max_length(5000))]
    pub isi: String,
    #[validate(required)]
    pub akses: String,
    pub disematkan: Option<bool>,
    pub kirim_email: Option<bool>,
    pub terbitkan: Option<bool>,
}

fn map_ann_err(is_inertia: bool, err: AnnouncementError) -> laravel::Result<Response> {
    match err {
        AnnouncementError::NotFound => Err(laravel::abort(404)),
        AnnouncementError::Validation(field, msg) => {
            if is_inertia {
                let errors = InvalidInput::new().with(field, msg);
                Ok(Redirect::back().with_errors(errors).into_response())
            } else {
                Ok(Response::new(Json(json!({
                    "message": msg,
                    "errors": { field: [msg] }
                })))
                .with_status(StatusCode::UNPROCESSABLE_ENTITY))
            }
        }
        AnnouncementError::Conflict(msg) => {
            if is_inertia {
                Ok(Redirect::back().with("error", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        AnnouncementError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn load_announcements_json(event_id: u64) -> laravel::Result<Vec<Value>> {
    let rows = Announcement::query()
        .filter(Announcement::event_id.eq(event_id))
        .order_by(Announcement::disematkan.desc())
        .order_by(Announcement::id.desc())
        .get()
        .await?;

    Ok(rows
        .into_iter()
        .map(|a| {
            json!({
                "id": a.id,
                "judul": a.judul,
                "isi": a.isi,
                "akses": a.akses,
                "disematkan": a.disematkan,
                "kirim_email": a.kirim_email,
                "diterbitkan_pada": a.diterbitkan_pada.map(|t| t.to_string()),
                "email_dikirim_pada": a.email_dikirim_pada.map(|t| t.to_string()),
                "diarsipkan_pada": a.diarsipkan_pada.map(|t| t.to_string()),
                "updated_at": a.updated_at.to_string(),
            })
        })
        .collect())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<AnnouncementForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match create_announcement(
        active.id,
        event_id,
        user.id,
        AnnouncementInput {
            judul: input.judul,
            isi: input.isi,
            akses: input.akses,
            disematkan: input.disematkan.unwrap_or(false),
            kirim_email: input.kirim_email.unwrap_or(false),
            terbitkan: input.terbitkan.unwrap_or(true),
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Pengumuman disimpan.")
            .into_response()),
        Err(err) => map_ann_err(is_inertia, err),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((event_id, ann_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<AnnouncementForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match update_announcement(
        active.id,
        event_id,
        ann_id,
        user.id,
        AnnouncementInput {
            judul: input.judul,
            isi: input.isi,
            akses: input.akses,
            disematkan: input.disematkan.unwrap_or(false),
            kirim_email: input.kirim_email.unwrap_or(false),
            terbitkan: input.terbitkan.unwrap_or(true),
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Pengumuman diperbarui.")
            .into_response()),
        Err(err) => map_ann_err(is_inertia, err),
    }
}

pub async fn send_email(
    Authenticated(user): Authenticated<User>,
    Params((event_id, ann_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match claim_and_dispatch_announcement_email(active.id, event_id, ann_id, user.id).await {
        Ok(count) => Ok(Redirect::back()
            .with(
                "status",
                format!("Email pengumuman sedang dikirim ke {count} penerima."),
            )
            .into_response()),
        Err(err) => map_ann_err(is_inertia, err),
    }
}

pub async fn archive(
    Authenticated(user): Authenticated<User>,
    Params((event_id, ann_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match archive_announcement(active.id, event_id, ann_id, user.id).await {
        Ok(()) => Ok(Redirect::back()
            .with("status", "Pengumuman diarsipkan.")
            .into_response()),
        Err(err) => map_ann_err(is_inertia, err),
    }
}
