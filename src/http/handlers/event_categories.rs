use laravel::auth::Authenticated;
use laravel::http::{HeaderMap, Json, Response, StatusCode};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::categories::{
    CategoryError, CreateCategoryInput, CreatePriceWaveInput, UpdateCategoryInput,
    archive_category, create_category, create_price_wave, delete_category, delete_price_wave,
    update_category, update_price_wave,
};
use crate::actions::events::{compute_event_phase, load_event_summary_payload, load_org_event};
use crate::http::middleware::current_active_org;
use crate::models::{Category, PriceWave, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CategoryForm {
    #[validate(required, max_length(100))]
    pub nama: String,
    pub slug: Option<String>,
    #[validate(required)]
    pub jenis: String,
    pub anggota_min: i32,
    pub anggota_maks: i32,
    pub deskripsi: Option<String>,
    pub harga: i32,
    pub kuota: i32,
    pub buka_pada: Option<String>,
    pub tutup_pada: Option<String>,
    pub tenggat_karya: Option<String>,
    pub bobot_penilaian: Option<Value>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct PriceWaveForm {
    #[validate(required, max_length(80))]
    pub nama: String,
    pub harga: i32,
    #[validate(required)]
    pub mulai_pada: String,
    #[validate(required)]
    pub berakhir_pada: String,
}

fn parse_ts(raw: Option<&str>) -> Option<Timestamp> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(ts) = s.parse::<Timestamp>() {
        return Some(ts);
    }
    // Support HTML datetime-local inputs (`YYYY-MM-DDTHH:MM`) interpreted as WIB (+07:00).
    let with_offset = if s.len() == 16 && s.contains('T') {
        format!("{s}:00+07:00")
    } else if s.len() == 19 && s.contains('T') {
        format!("{s}+07:00")
    } else {
        return None;
    };
    with_offset.parse::<Timestamp>().ok()
}

fn map_cat_err(is_inertia: bool, err: CategoryError) -> laravel::Result<Response> {
    match err {
        CategoryError::NotFound => Err(laravel::abort(404)),
        CategoryError::Validation(field, msg) => {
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
        CategoryError::Conflict(msg) => {
            if is_inertia {
                Ok(Redirect::back().with("error", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        CategoryError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn index(Params(event_id): Params<u64>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let (branding, _, _, logo_token, poster_token, _) = load_event_summary_payload(&event).await?;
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
        let wave_items: Vec<Value> = waves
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
            "deskripsi": c.deskripsi,
            "harga": c.harga,
            "kuota": c.kuota,
            "terisi": c.terisi,
            "buka_pada": c.buka_pada.map(|t| t.to_string()),
            "tutup_pada": c.tutup_pada.map(|t| t.to_string()),
            "tenggat_karya": c.tenggat_karya.map(|t| t.to_string()),
            "bobot_penilaian": c.bobot_penilaian,
            "diarsipkan_pada": c.diarsipkan_pada.map(|t| t.to_string()),
            "waves": wave_items,
        }));
    }

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let phase = compute_event_phase(&event, laravel::now().timestamp());

    Ok(inertia::render(
        "Dashboard/Event/Kategori",
        props! {
            "event" => json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "status": event.status,
                "phase": phase.as_str(),
                "jenis": event.jenis,
                "tanggal_selesai": event.tanggal_selesai.map(|d| d.to_string()),
            }),
            "branding" => branding.map(|b| json!({
                "template_slug": b.template_slug,
                "nama_penyelenggara": b.nama_penyelenggara,
                "warna_utama": b.warna_utama,
                "font_pasangan": b.font_pasangan,
                "logo_token": logo_token,
                "poster_token": poster_token,
            })),
            "categories" => cat_items,
            "portalBase" => portal_base,
        },
    ))
}

fn parse_optional_ts(
    raw: Option<&str>,
    field: &'static str,
) -> Result<Option<Timestamp>, CategoryError> {
    let Some(s) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    parse_ts(Some(s)).map(Some).ok_or_else(|| {
        CategoryError::Validation(field, "Format tanggal dan waktu tidak valid.".to_owned())
    })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<CategoryForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let buka_pada = match parse_optional_ts(input.buka_pada.as_deref(), "buka_pada") {
        Ok(v) => v,
        Err(err) => return map_cat_err(is_inertia, err),
    };
    let tutup_pada = match parse_optional_ts(input.tutup_pada.as_deref(), "tutup_pada") {
        Ok(v) => v,
        Err(err) => return map_cat_err(is_inertia, err),
    };
    let tenggat_karya = match parse_optional_ts(input.tenggat_karya.as_deref(), "tenggat_karya") {
        Ok(v) => v,
        Err(err) => return map_cat_err(is_inertia, err),
    };

    match create_category(
        active.id,
        event_id,
        user.id,
        CreateCategoryInput {
            nama: input.nama,
            slug: input.slug,
            jenis: input.jenis,
            anggota_min: input.anggota_min,
            anggota_maks: input.anggota_maks,
            deskripsi: input.deskripsi,
            harga: input.harga,
            kuota: input.kuota,
            buka_pada,
            tutup_pada,
            tenggat_karya,
            bobot_penilaian: input.bobot_penilaian,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Kategori ditambahkan.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((event_id, cat_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<CategoryForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let buka_pada = match parse_optional_ts(input.buka_pada.as_deref(), "buka_pada") {
        Ok(v) => v,
        Err(err) => return map_cat_err(is_inertia, err),
    };
    let tutup_pada = match parse_optional_ts(input.tutup_pada.as_deref(), "tutup_pada") {
        Ok(v) => v,
        Err(err) => return map_cat_err(is_inertia, err),
    };
    let tenggat_karya = match parse_optional_ts(input.tenggat_karya.as_deref(), "tenggat_karya") {
        Ok(v) => v,
        Err(err) => return map_cat_err(is_inertia, err),
    };

    match update_category(
        active.id,
        event_id,
        cat_id,
        user.id,
        UpdateCategoryInput {
            nama: input.nama,
            jenis: input.jenis,
            anggota_min: input.anggota_min,
            anggota_maks: input.anggota_maks,
            deskripsi: input.deskripsi,
            harga: input.harga,
            kuota: input.kuota,
            buka_pada,
            tutup_pada,
            tenggat_karya,
            bobot_penilaian: input.bobot_penilaian,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Kategori diperbarui.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}

pub async fn archive(
    Authenticated(user): Authenticated<User>,
    Params((event_id, cat_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match archive_category(active.id, event_id, cat_id, user.id).await {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Kategori diarsipkan.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((event_id, cat_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match delete_category(active.id, event_id, cat_id, user.id).await {
        Ok(()) => Ok(Redirect::back()
            .with("status", "Kategori dihapus.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}

pub async fn store_wave(
    Params((event_id, cat_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<PriceWaveForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let Some(mulai) = parse_ts(Some(&input.mulai_pada)) else {
        return map_cat_err(
            is_inertia,
            CategoryError::Validation("mulai_pada", "Format waktu mulai tidak valid.".to_owned()),
        );
    };
    let Some(berakhir) = parse_ts(Some(&input.berakhir_pada)) else {
        return map_cat_err(
            is_inertia,
            CategoryError::Validation("berakhir_pada", "Format waktu berakhir tidak valid.".to_owned()),
        );
    };

    match create_price_wave(
        active.id,
        event_id,
        cat_id,
        CreatePriceWaveInput {
            nama: input.nama,
            harga: input.harga,
            mulai_pada: mulai,
            berakhir_pada: berakhir,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Gelombang harga ditambahkan.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}

pub async fn update_wave(
    Params((event_id, cat_id, wave_id)): Params<(u64, u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<PriceWaveForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let Some(mulai) = parse_ts(Some(&input.mulai_pada)) else {
        return map_cat_err(
            is_inertia,
            CategoryError::Validation("mulai_pada", "Format waktu mulai tidak valid.".to_owned()),
        );
    };
    let Some(berakhir) = parse_ts(Some(&input.berakhir_pada)) else {
        return map_cat_err(
            is_inertia,
            CategoryError::Validation("berakhir_pada", "Format waktu berakhir tidak valid.".to_owned()),
        );
    };

    match update_price_wave(
        active.id,
        event_id,
        cat_id,
        wave_id,
        CreatePriceWaveInput {
            nama: input.nama,
            harga: input.harga,
            mulai_pada: mulai,
            berakhir_pada: berakhir,
        },
    )
    .await
    {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Gelombang harga diperbarui.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}

pub async fn destroy_wave(
    Params((event_id, cat_id, wave_id)): Params<(u64, u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match delete_price_wave(active.id, event_id, cat_id, wave_id).await {
        Ok(()) => Ok(Redirect::back()
            .with("status", "Gelombang harga dihapus.")
            .into_response()),
        Err(err) => map_cat_err(is_inertia, err),
    }
}
