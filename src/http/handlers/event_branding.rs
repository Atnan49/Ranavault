use laravel::auth::Authenticated;
use laravel::http::{HeaderMap, Json, Response, StatusCode};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::branding::{
    BrandingError, VALID_SECTIONS, list_branding_revisions, live_snapshot_from_branding,
    normalize_section_order, presets_json, publish_branding, restore_branding_revision,
    save_branding_draft,
};
use crate::actions::events::{compute_event_phase, load_event_summary_payload, load_org_event};
use crate::http::handlers::portal::portal_scheme;
use crate::http::middleware::current_active_org;
use crate::models::{Category, MediaFile, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveBrandingDraftForm {
    pub gaya_linimasa: Option<String>,
    pub section_styles_json: Option<Value>,
    pub decorations_json: Option<Value>,
    pub section_order_json: Option<Value>,
    pub istilah_json: Option<Value>,
}

fn map_branding_err(is_inertia: bool, err: BrandingError) -> laravel::Result<Response> {
    match err {
        BrandingError::NotFound => Err(laravel::abort(404)),
        BrandingError::Validation(field, msg) => {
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
        BrandingError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn studio_page(Params(event_id): Params<u64>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let (branding, sections, _, logo_token, poster_token, _) =
        load_event_summary_payload(&event).await?;
    let revisions = list_branding_revisions(event.id).await?;
    let categories = Category::query()
        .filter(Category::event_id.eq(event.id))
        .order_by(Category::id.asc())
        .get()
        .await?;

    let mut cat_items = Vec::with_capacity(categories.len());
    for c in categories {
        if c.diarsipkan_pada.is_some() {
            continue;
        }
        let image_token = match c.image_media_id {
            Some(mid) => MediaFile::find(mid)
                .await?
                .filter(|m| m.is_public && m.organization_id == event.organization_id)
                .map(|m| m.public_token),
            None => None,
        };
        cat_items.push(json!({
            "id": c.id,
            "nama": c.nama,
            "harga": c.harga,
            "kuota": c.kuota,
            "image_token": image_token,
        }));
    }

    let live_snapshot = branding
        .as_ref()
        .map(live_snapshot_from_branding)
        .unwrap_or_else(|| {
            json!({
                "gaya_linimasa": "kartu",
                "section_styles_json": {},
                "decorations_json": {},
                "section_order_json": VALID_SECTIONS,
                "istilah_json": {},
            })
        });

    let working_snapshot = branding
        .as_ref()
        .and_then(|b| b.draft_json.clone())
        .unwrap_or_else(|| live_snapshot.clone());

    let revisions_json: Vec<Value> = revisions
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "versi": r.versi,
                "created_at": r.created_at.to_string(),
                "snapshot_json": r.snapshot_json,
            })
        })
        .collect();

    let sections_json: Vec<Value> = sections
        .into_iter()
        .map(|s| {
            json!({
                "jenis": s.jenis,
                "isi_json": s.isi_json,
                "urutan": s.urutan,
                "tampil": s.tampil,
            })
        })
        .collect();

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let phase = compute_event_phase(&event, laravel::now().timestamp());

    Ok(inertia::render(
        "Dashboard/Event/Tampilan",
        props! {
            "event" => json!({
                "id": event.id,
                "judul": event.judul,
                "deskripsi_singkat": event.deskripsi_singkat,
                "jadwal_teks": event.jadwal_teks,
                "lokasi": event.lokasi,
                "subdomain": event.subdomain,
                "status": event.status,
                "phase": phase.as_str(),
                "jenis": event.jenis,
            }),
            "branding" => branding.as_ref().map(|b| json!({
                "template_slug": b.template_slug,
                "nama_penyelenggara": b.nama_penyelenggara,
                "warna_utama": b.warna_utama,
                "font_pasangan": b.font_pasangan,
                "logo_token": logo_token,
                "poster_token": poster_token,
                "active_revision": b.active_revision,
                "has_draft": b.draft_json.is_some(),
                "gaya_linimasa": b.gaya_linimasa,
                "section_order_json": normalize_section_order(Some(&b.section_order_json)),
                "section_styles_json": b.section_styles_json,
                "decorations_json": b.decorations_json,
                "istilah_json": b.istilah_json,
            })).unwrap_or_else(|| json!({
                "template_slug": event.jenis,
                "nama_penyelenggara": null,
                "warna_utama": "#2F5BD8",
                "font_pasangan": "inter",
                "logo_token": logo_token,
                "poster_token": poster_token,
                "active_revision": 0,
                "has_draft": false,
                "gaya_linimasa": "kartu",
                "section_order_json": VALID_SECTIONS,
                "section_styles_json": {},
                "decorations_json": {},
                "istilah_json": {},
            })),
            "workingDraft" => working_snapshot,
            "liveSnapshot" => live_snapshot,
            "revisions" => revisions_json,
            "presets" => presets_json(),
            "sections" => sections_json,
            "categories" => cat_items,
            "portalBase" => portal_base,
            "portalScheme" => portal_scheme(),
        },
    ))
}

pub async fn save_draft(
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<SaveBrandingDraftForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let raw = json!({
        "gaya_linimasa": input.gaya_linimasa,
        "section_styles_json": input.section_styles_json,
        "decorations_json": input.decorations_json,
        "section_order_json": input.section_order_json,
        "istilah_json": input.istilah_json,
    });

    match save_branding_draft(active.id, event_id, raw).await {
        Ok(saved) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", "Draf tampilan portal disimpan.")
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({ "draft": saved }))))
            }
        }
        Err(err) => map_branding_err(is_inertia, err),
    }
}

pub async fn publish(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match publish_branding(active.id, event_id, user.id).await {
        Ok(rev) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", format!("Tampilan portal diterbitkan (revisi v{}).", rev.versi))
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({
                    "revision_id": rev.id,
                    "versi": rev.versi,
                }))))
            }
        }
        Err(err) => map_branding_err(is_inertia, err),
    }
}

pub async fn restore_revision(
    Params((event_id, revision_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match restore_branding_revision(active.id, event_id, revision_id).await {
        Ok(draft) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", "Revisi dimuat ke draf. Klik Terbitkan untuk menerapkan ke portal.")
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({ "draft": draft }))))
            }
        }
        Err(err) => map_branding_err(is_inertia, err),
    }
}
