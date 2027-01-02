use laravel::auth::Authenticated;
use laravel::http::{HeaderMap, Json, Response, StatusCode, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::events::{
    CreateDraftInput, EventActionError, UpdateBasicsInput, UpdateIdentityInput, UpdatePaymentInput,
    UpdateSettingsInput, archive_event, attach_event_media, compute_event_phase,
    create_draft_event, delete_draft_event, load_event_summary_payload, load_org_event, parse_date,
    publish_event, update_event_basics, update_event_identity, update_event_payment,
    update_event_sections, update_event_settings,
};
use crate::actions::media::{MediaError, store_event_media};
use crate::actions::subdomains::{SubdomainError, validate_subdomain};
use crate::http::middleware::current_active_org;
use crate::models::{Category, Event, FormField, OrgRole, PriceWave, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateDraftForm {
    #[validate(required, max_length(140))]
    pub judul: String,
    #[validate(required)]
    pub jenis: String,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_mulai: Option<String>,
    pub tanggal_selesai: Option<String>,
    pub mode_akses_peserta: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBasicsForm {
    #[validate(required, max_length(140))]
    pub judul: String,
    #[validate(required)]
    pub jenis: String,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_mulai: Option<String>,
    pub tanggal_selesai: Option<String>,
    pub mode_akses_peserta: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateIdentityForm {
    #[validate(required, max_length(40))]
    pub subdomain: String,
    #[validate(required)]
    pub template_slug: String,
    pub nama_penyelenggara: Option<String>,
    #[validate(required, max_length(20))]
    pub warna_utama: String,
    #[validate(required, max_length(40))]
    pub font_pasangan: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePaymentForm {
    pub bank_nama: Option<String>,
    pub rekening_nomor: Option<String>,
    pub rekening_atas_nama: Option<String>,
    pub info_pembayaran: Option<String>,
    pub batas_bayar_jam: i32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSectionsForm {
    pub linimasa: Option<Value>,
    pub faq: Option<Value>,
    pub kontak: Option<Value>,
    pub tampil_linimasa: Option<bool>,
    pub tampil_faq: Option<bool>,
    pub tampil_kontak: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSettingsForm {
    pub judul: Option<String>,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_selesai: Option<String>,
    pub mode_akses_peserta: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UploadEventMediaForm {
    #[validate(required, max_kilobytes(2048))]
    pub file: UploadedFile,
}

pub(crate) fn is_inertia_req(headers: &HeaderMap) -> bool {
    headers.contains_key("x-inertia")
}

fn map_event_err(is_inertia: bool, err: EventActionError) -> laravel::Result<Response> {
    match err {
        EventActionError::NotFound => Err(laravel::abort(404)),
        EventActionError::Forbidden(msg) => {
            if is_inertia {
                Ok(Redirect::back().with("error", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::FORBIDDEN))
            }
        }
        EventActionError::Validation(field, msg) => {
            if is_inertia {
                let errors = laravel::validation::InvalidInput::new().with(field, msg);
                Ok(Redirect::back().with_errors(errors).into_response())
            } else {
                Ok(Response::new(Json(json!({
                    "message": msg,
                    "errors": { field: [msg] }
                })))
                .with_status(StatusCode::UNPROCESSABLE_ENTITY))
            }
        }
        EventActionError::ButuhPaket(msg) => Ok(Response::new(Json(json!({ "message": msg })))
            .with_status(StatusCode::PAYMENT_REQUIRED)),
        EventActionError::Conflict(msg) => {
            if is_inertia {
                Ok(Redirect::back().with("error", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        EventActionError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub(crate) fn serialize_event(event: &Event) -> Value {
    let phase = compute_event_phase(event, laravel::now().timestamp());
    json!({
        "id": event.id,
        "organization_id": event.organization_id,
        "subdomain": event.subdomain,
        "judul": event.judul,
        "status": event.status,
        "phase": phase.as_str(),
        "jenis": event.jenis,
        "deskripsi_singkat": event.deskripsi_singkat,
        "jadwal_teks": event.jadwal_teks,
        "lokasi": event.lokasi,
        "tanggal_mulai": event.tanggal_mulai.map(|d| d.to_string()),
        "tanggal_selesai": event.tanggal_selesai.map(|d| d.to_string()),
        "original_end_date": event.original_end_date.map(|d| d.to_string()),
        "grace_days": event.grace_days,
        "mode_akses_peserta": event.mode_akses_peserta,
        "subdomain_terpilih": event.subdomain_terpilih,
        "bank_nama": event.bank_nama,
        "rekening_nomor": event.rekening_nomor,
        "rekening_atas_nama": event.rekening_atas_nama,
        "info_pembayaran": event.info_pembayaran,
        "batas_bayar_jam": event.batas_bayar_jam,
        "published_at": event.published_at.map(|t| t.to_string()),
    })
}

async fn build_event_props(event: &Event) -> laravel::Result<Value> {
    let (branding, sections, templates, logo_token, poster_token, qris_token) =
        load_event_summary_payload(event).await?;
    let categories = Category::query()
        .filter(Category::event_id.eq(event.id))
        .order_by(Category::id.asc())
        .get()
        .await?;
    let mut cat_items = Vec::with_capacity(categories.len());
    for c in categories {
        let waves = PriceWave::query()
            .filter(PriceWave::category_id.eq(c.id))
            .order_by(PriceWave::mulai_pada.asc())
            .get()
            .await?;
        let wave_json: Vec<Value> = waves
            .into_iter()
            .map(|w| {
                json!({
                    "id": w.id,
                    "nama": w.nama,
                    "harga": w.harga,
                    "mulai_pada": w.mulai_pada.to_string(),
                    "berakhir_pada": w.berakhir_pada.to_string(),
                })
            })
            .collect();
        cat_items.push(json!({
            "id": c.id,
            "nama": c.nama,
            "slug": c.slug,
            "jenis": c.jenis,
            "anggota_min": c.anggota_min,
            "anggota_maks": c.anggota_maks,
            "harga": c.harga,
            "kuota": c.kuota,
            "terisi": c.terisi,
            "diarsipkan_pada": c.diarsipkan_pada.map(|t| t.to_string()),
            "waves": wave_json,
        }));
    }

    let fields = FormField::query()
        .filter(FormField::event_id.eq(event.id))
        .order_by(FormField::urutan.asc())
        .order_by(FormField::id.asc())
        .get()
        .await?;
    let field_items: Vec<Value> = fields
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

    let templates_json: Vec<Value> = templates
        .into_iter()
        .map(|t| {
            json!({
                "slug": t.slug,
                "nama": t.nama,
                "jenis": t.jenis,
                "config_json": t.config_json,
            })
        })
        .collect();

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();

    Ok(json!({
        "event": serialize_event(event),
        "branding": branding.map(|b| json!({
            "template_slug": b.template_slug,
            "nama_penyelenggara": b.nama_penyelenggara,
            "warna_utama": b.warna_utama,
            "font_pasangan": b.font_pasangan,
            "logo_token": logo_token,
            "poster_token": poster_token,
        })).unwrap_or_else(|| json!({
            "template_slug": event.jenis,
            "nama_penyelenggara": null,
            "warna_utama": "#2F5BD8",
            "font_pasangan": "inter",
            "logo_token": logo_token,
            "poster_token": poster_token,
        })),
        "qrisToken": qris_token,
        "sections": sections_json,
        "templates": templates_json,
        "categories": cat_items,
        "formFields": field_items,
        "documents": crate::http::handlers::event_documents::load_documents_json(event.id, event.organization_id).await?,
        "portalBase": portal_base,
        "portalScheme": crate::http::handlers::portal::portal_scheme(),
    }))
}

pub async fn show(Params(event_id): Params<u64>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let payload = build_event_props(&event).await?;
    let can_manage = matches!(active.role, OrgRole::Pemilik | OrgRole::AdminEvent);

    Ok(inertia::render(
        "Dashboard/Event/Show",
        props! {
            "eventData" => payload,
            "canManageEvents" => can_manage,
        },
    ))
}

pub async fn create_page() -> laravel::Result<Page> {
    let active = current_active_org()?;
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();

    Ok(inertia::render(
        "Dashboard/Event/Wizard",
        props! {
            "step" => 1,
            "isNew" => true,
            "eventData" => json!({
                "event": null,
                "branding": {
                    "template_slug": "lomba",
                    "nama_penyelenggara": active.nama,
                    "warna_utama": "#2F5BD8",
                    "font_pasangan": "inter",
                    "logo_token": null,
                    "poster_token": null,
                },
                "qrisToken": null,
                "sections": [],
                "templates": [],
                "categories": [],
                "formFields": [],
                "documents": [],
                "portalBase": portal_base,
                "portalScheme": crate::http::handlers::portal::portal_scheme(),
            }),
        },
    ))
}

fn parse_optional_date(
    raw: Option<&str>,
    field: &'static str,
) -> Result<Option<laravel::time::civil::Date>, EventActionError> {
    let Some(s) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    parse_date(s).map(Some).ok_or_else(|| {
        EventActionError::Validation(field, "Format tanggal tidak valid (gunakan YYYY-MM-DD).".to_owned())
    })
}

pub async fn store_draft(
    Authenticated(user): Authenticated<User>,
    headers: HeaderMap,
    Valid(input): Valid<CreateDraftForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);
    let tanggal_mulai = match parse_optional_date(input.tanggal_mulai.as_deref(), "tanggal_mulai") {
        Ok(d) => d,
        Err(err) => return map_event_err(is_inertia, err),
    };
    let tanggal_selesai = match parse_optional_date(input.tanggal_selesai.as_deref(), "tanggal_selesai") {
        Ok(d) => d,
        Err(err) => return map_event_err(is_inertia, err),
    };

    match create_draft_event(
        active.id,
        user.id,
        CreateDraftInput {
            judul: input.judul,
            jenis: input.jenis,
            deskripsi_singkat: input.deskripsi_singkat,
            jadwal_teks: input.jadwal_teks,
            lokasi: input.lokasi,
            tanggal_mulai,
            tanggal_selesai,
            mode_akses_peserta: input.mode_akses_peserta,
        },
    )
    .await
    {
        Ok(event) => Ok(Redirect::to(&format!("/dashboard/event/{}/buat/2", event.id))
            .with("status", "Draf event dibuat.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

fn query_param<'a>(request: &'a Request, key: &str) -> Option<&'a str> {
    let q = request.uri().query()?;
    q.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key { Some(v) } else { None }
    })
}

pub async fn check_subdomain(request: Request) -> laravel::Result<Json<Value>> {
    let active = current_active_org()?;
    let raw = query_param(&request, "nama").unwrap_or("");
    let exclude_id = query_param(&request, "event_id")
        .and_then(|v| v.parse::<u64>().ok());

    match validate_subdomain(raw) {
        Err(SubdomainError::InvalidFormat) => Ok(Json(json!({
            "available": false,
            "normalized": raw.trim().to_ascii_lowercase(),
            "reason": "Gunakan 3 hingga 40 karakter huruf kecil, angka, atau tanda hubung."
        }))),
        Err(SubdomainError::Reserved) => Ok(Json(json!({
            "available": false,
            "normalized": raw.trim().to_ascii_lowercase(),
            "reason": "Nama subdomain ini dilindungi sistem."
        }))),
        Ok(normalized) => {
            let existing = Event::first_where(Event::subdomain.eq(&normalized)).await?;
            let available = match existing {
                None => true,
                Some(ev) => {
                    ev.organization_id == active.id && exclude_id == Some(ev.id)
                }
            };
            Ok(Json(json!({
                "available": available,
                "normalized": normalized,
                "reason": if available { Value::Null } else { json!("Subdomain sudah digunakan event lain.") }
            })))
        }
    }
}

pub async fn wizard_step(Params((event_id, langkah)): Params<(u64, u8)>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let step = langkah.clamp(1, 7);
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let payload = build_event_props(&event).await?;

    Ok(inertia::render(
        "Dashboard/Event/Wizard",
        props! {
            "step" => step,
            "isNew" => false,
            "eventData" => payload,
        },
    ))
}

pub async fn update_basics(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<UpdateBasicsForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);
    let tanggal_mulai = match parse_optional_date(input.tanggal_mulai.as_deref(), "tanggal_mulai") {
        Ok(d) => d,
        Err(err) => return map_event_err(is_inertia, err),
    };
    let tanggal_selesai = match parse_optional_date(input.tanggal_selesai.as_deref(), "tanggal_selesai") {
        Ok(d) => d,
        Err(err) => return map_event_err(is_inertia, err),
    };

    match update_event_basics(
        active.id,
        event_id,
        user.id,
        UpdateBasicsInput {
            judul: input.judul,
            jenis: input.jenis,
            deskripsi_singkat: input.deskripsi_singkat,
            jadwal_teks: input.jadwal_teks,
            lokasi: input.lokasi,
            tanggal_mulai,
            tanggal_selesai,
            mode_akses_peserta: input.mode_akses_peserta,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Info dasar event diperbarui.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn update_identity(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<UpdateIdentityForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);

    match update_event_identity(
        active.id,
        event_id,
        user.id,
        UpdateIdentityInput {
            subdomain: input.subdomain,
            template_slug: input.template_slug,
            nama_penyelenggara: input.nama_penyelenggara,
            warna_utama: input.warna_utama,
            font_pasangan: input.font_pasangan,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Identitas portal event diperbarui.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn update_payment(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<UpdatePaymentForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);

    match update_event_payment(
        active.id,
        event_id,
        user.id,
        UpdatePaymentInput {
            bank_nama: input.bank_nama,
            rekening_nomor: input.rekening_nomor,
            rekening_atas_nama: input.rekening_atas_nama,
            info_pembayaran: input.info_pembayaran,
            batas_bayar_jam: input.batas_bayar_jam,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Pengaturan pembayaran diperbarui.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn upload_media(
    Params((event_id, slot)): Params<(u64, String)>,
    headers: HeaderMap,
    Valid(input): Valid<UploadEventMediaForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);
    let slot_norm = slot.trim().to_ascii_lowercase();
    let is_core_slot = matches!(slot_norm.as_str(), "logo" | "poster" | "qris");
    let is_studio_slot = crate::actions::branding::is_valid_studio_upload_slot(&slot_norm);
    if !is_core_slot && !is_studio_slot {
        return map_event_err(
            is_inertia,
            EventActionError::Validation(
                "slot",
                "Slot media tidak dikenal.".to_owned(),
            ),
        );
    }

    let event = match load_org_event(active.id, event_id).await {
        Ok(ev) => ev,
        Err(err) => return map_event_err(is_inertia, err),
    };
    if let Err(err) = crate::actions::events::ensure_editable(&event) {
        return map_event_err(is_inertia, err);
    }

    let bytes = input
        .file
        .bytes()
        .await
        .map_err(|e| laravel::Error::msg(format!("failed to read uploaded file: {e}")))?;
    let is_public = slot_norm != "qris";

    let saved = match store_event_media(active.id, input.file.client_name(), &bytes, is_public).await
    {
        Ok(m) => m,
        Err(MediaError::Empty) => {
            return map_event_err(
                is_inertia,
                EventActionError::Validation("file", "Berkas kosong.".to_owned()),
            );
        }
        Err(MediaError::TooLarge) => {
            return map_event_err(
                is_inertia,
                EventActionError::Validation("file", "Ukuran gambar maksimal 2 MB.".to_owned()),
            );
        }
        Err(MediaError::UnsupportedFormat) => {
            return map_event_err(
                is_inertia,
                EventActionError::Validation(
                    "file",
                    "Format gambar tidak didukung. Gunakan PNG, JPG, atau WebP.".to_owned(),
                ),
            );
        }
        Err(MediaError::Storage(msg)) => return Err(laravel::Error::msg(msg)),
    };

    if is_core_slot {
        if let Err(err) = attach_event_media(active.id, event_id, &slot_norm, saved.id).await {
            let _ = laravel::storage::delete(&saved.path).await;
            let mid = saved.id as i64;
            let _ = laravel::db::query!("DELETE FROM media_files WHERE id = {mid}")
                .delete()
                .await;
            return map_event_err(is_inertia, err);
        }
    }

    if is_inertia && is_core_slot {
        Ok(Redirect::back()
            .with("status", "Gambar berhasil diunggah.")
            .into_response())
    } else {
        Ok(Response::new(Json(json!({
            "slot": slot_norm,
            "public_token": saved.public_token,
            "mime_type": saved.mime_type,
        }))))
    }
}

fn sanitize_linimasa(raw: Option<Value>) -> Value {
    let items = raw
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .take(20)
        .filter_map(|item| {
            let obj = item.as_object()?;
            let judul = obj
                .get("judul")
                .and_then(Value::as_str)
                .map(|s| s.trim().chars().take(120).collect::<String>())
                .filter(|s| !s.is_empty())?;
            let tanggal = obj
                .get("tanggal")
                .and_then(Value::as_str)
                .map(|s| s.trim().chars().take(80).collect::<String>())
                .unwrap_or_default();
            Some(json!({ "judul": judul, "tanggal": tanggal }))
        })
        .collect::<Vec<_>>();
    Value::Array(items)
}

fn sanitize_faq(raw: Option<Value>) -> Value {
    let items = raw
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .take(20)
        .filter_map(|item| {
            let obj = item.as_object()?;
            let tanya = obj
                .get("tanya")
                .and_then(Value::as_str)
                .map(|s| s.trim().chars().take(200).collect::<String>())
                .filter(|s| !s.is_empty())?;
            let jawab = obj
                .get("jawab")
                .and_then(Value::as_str)
                .map(|s| s.trim().chars().take(800).collect::<String>())
                .filter(|s| !s.is_empty())?;
            Some(json!({ "tanya": tanya, "jawab": jawab }))
        })
        .collect::<Vec<_>>();
    Value::Array(items)
}

fn sanitize_kontak(raw: Option<Value>) -> Value {
    let Some(obj) = raw.and_then(|v| v.as_object().cloned()) else {
        return json!({});
    };
    let clean = |key: &str, max: usize| {
        obj.get(key)
            .and_then(Value::as_str)
            .map(|s| s.trim().chars().take(max).collect::<String>())
            .unwrap_or_default()
    };
    json!({
        "email": clean("email", 160),
        "whatsapp": clean("whatsapp", 40),
        "instagram": clean("instagram", 80),
    })
}

pub async fn update_sections(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<UpdateSectionsForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);

    let linimasa = sanitize_linimasa(input.linimasa);
    let faq = sanitize_faq(input.faq);
    let kontak = sanitize_kontak(input.kontak);

    match update_event_sections(
        active.id,
        event_id,
        user.id,
        linimasa,
        faq,
        kontak,
        input.tampil_linimasa.unwrap_or(true),
        input.tampil_faq.unwrap_or(true),
        input.tampil_kontak.unwrap_or(true),
    )
    .await
    {
        Ok(()) => Ok(Redirect::back()
            .with("status", "Konten halaman event diperbarui.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn settings_page(Params(event_id): Params<u64>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let payload = build_event_props(&event).await?;

    Ok(inertia::render(
        "Dashboard/Event/Pengaturan",
        props! {
            "eventData" => payload,
            "isOwner" => active.role == OrgRole::Pemilik,
        },
    ))
}

pub async fn update_settings(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<UpdateSettingsForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);
    let tanggal_selesai = match parse_optional_date(input.tanggal_selesai.as_deref(), "tanggal_selesai") {
        Ok(d) => d,
        Err(err) => return map_event_err(is_inertia, err),
    };

    match update_event_settings(
        active.id,
        event_id,
        user.id,
        UpdateSettingsInput {
            judul: input.judul,
            deskripsi_singkat: input.deskripsi_singkat,
            jadwal_teks: input.jadwal_teks,
            lokasi: input.lokasi,
            tanggal_selesai,
            mode_akses_peserta: input.mode_akses_peserta,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Pengaturan event diperbarui.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn publish(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);
    let verified = user.email_verified_at.is_some();

    match publish_event(active.id, event_id, user.id, verified).await {
        Err(EventActionError::ButuhPaket(msg)) if is_inertia => {
            Ok(Redirect::to(&format!("/dashboard/event/{event_id}/paket"))
                .with("error", msg)
                .into_response())
        }
        Ok(_) => Ok(Redirect::to(&format!("/dashboard/event/{event_id}"))
            .with("status", "Event berhasil diterbitkan.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn archive(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);

    match archive_event(active.id, event_id, user.id).await {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Event ditutup dan diarsipkan.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = is_inertia_req(&headers);

    match delete_draft_event(active.id, event_id, user.id).await {
        Ok(()) => Ok(Redirect::to("/dashboard")
            .with("status", "Draf event dihapus.")
            .into_response()),
        Err(err) => map_event_err(is_inertia, err),
    }
}
