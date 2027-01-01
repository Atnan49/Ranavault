use laravel::http::{HeaderMap, Json, Response, StatusCode};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::events::{compute_event_phase, load_org_event};
use crate::actions::form_fields::{
    FormFieldError, FormFieldInput, archive_form_field, create_form_field, move_form_field,
    update_form_field,
};
use crate::http::middleware::current_active_org;
use crate::models::FormField;

#[laravel::input]
#[validate(authenticated)]
pub struct FormFieldRequest {
    #[validate(required, max_length(120))]
    pub label: String,
    #[validate(required)]
    pub jenis: String,
    pub wajib: Option<bool>,
    pub opsi_json: Option<Value>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MoveFieldRequest {
    #[validate(required)]
    pub arah: String,
}

fn map_field_err(is_inertia: bool, err: FormFieldError) -> laravel::Result<Response> {
    match err {
        FormFieldError::NotFound => Err(laravel::abort(404)),
        FormFieldError::Validation(field, msg) => {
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
        FormFieldError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn index(Params(event_id): Params<u64>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let fields = FormField::query()
        .filter(FormField::event_id.eq(event.id))
        .order_by(FormField::urutan.asc())
        .order_by(FormField::id.asc())
        .get()
        .await?;
    let items: Vec<Value> = fields
        .into_iter()
        .map(|f| {
            json!({
                "id": f.id,
                "label": f.label,
                "jenis": f.jenis,
                "wajib": f.wajib,
                "opsi_json": f.opsi_json,
                "urutan": f.urutan,
                "is_system": f.is_system,
                "diarsipkan_pada": f.diarsipkan_pada.map(|t| t.to_string()),
            })
        })
        .collect();

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let phase = compute_event_phase(&event, laravel::now().timestamp());

    Ok(inertia::render(
        "Dashboard/Event/Form",
        props! {
            "event" => json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "status": event.status,
                "phase": phase.as_str(),
            }),
            "formFields" => items,
            "portalBase" => portal_base,
            "portalScheme" => crate::http::handlers::portal::portal_scheme(),
        },
    ))
}

pub async fn store(
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<FormFieldRequest>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match create_form_field(
        active.id,
        event_id,
        FormFieldInput {
            label: input.label,
            jenis: input.jenis,
            wajib: input.wajib.unwrap_or(false),
            opsi_json: input.opsi_json.unwrap_or_else(|| json!([])),
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Isian formulir ditambahkan.")
            .into_response()),
        Err(err) => map_field_err(is_inertia, err),
    }
}

pub async fn update(
    Params((event_id, field_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<FormFieldRequest>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match update_form_field(
        active.id,
        event_id,
        field_id,
        FormFieldInput {
            label: input.label,
            jenis: input.jenis,
            wajib: input.wajib.unwrap_or(false),
            opsi_json: input.opsi_json.unwrap_or_else(|| json!([])),
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Isian formulir diperbarui.")
            .into_response()),
        Err(err) => map_field_err(is_inertia, err),
    }
}

pub async fn move_field(
    Params((event_id, field_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<MoveFieldRequest>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match move_form_field(active.id, event_id, field_id, input.arah.trim()).await {
        Ok(()) => Ok(Redirect::back().into_response()),
        Err(err) => map_field_err(is_inertia, err),
    }
}

pub async fn archive(
    Params((event_id, field_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match archive_form_field(active.id, event_id, field_id).await {
        Ok(()) => Ok(Redirect::back()
            .with("status", "Isian formulir diarsipkan.")
            .into_response()),
        Err(err) => map_field_err(is_inertia, err),
    }
}
