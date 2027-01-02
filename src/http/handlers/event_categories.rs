use laravel::auth::Authenticated;
use laravel::http::{HeaderMap, Json, Response, StatusCode, UploadedFile};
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
use crate::actions::events::{
    compute_event_phase, ensure_editable, load_event_summary_payload, load_org_event,
};
use crate::actions::media::{MediaError, store_event_media};
use crate::http::middleware::current_active_org;
use crate::models::{Category, MediaFile, PriceWave, User};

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
    pub tautan_grup_wa: Option<String>,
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

#[laravel::input]
#[validate(authenticated)]
pub struct UploadCategoryImageForm {
    #[validate(required, max_kilobytes(2048))]
    pub file: UploadedFile,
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
            "tautan_grup_wa": c.tautan_grup_wa,
            "image_token": image_token,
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
                "mode_akses_peserta": event.mode_akses_peserta,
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
            "portalScheme" => crate::http::handlers::portal::portal_scheme(),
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
            tautan_grup_wa: input.tautan_grup_wa,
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
            tautan_grup_wa: input.tautan_grup_wa,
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

pub async fn upload_image(
    Params((event_id, cat_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<UploadCategoryImageForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    if let Err(err) = ensure_editable(&event) {
        return map_cat_err(
            is_inertia,
            match err {
                crate::actions::events::EventActionError::Validation(f, m) => {
                    CategoryError::Validation(f, m)
                }
                _ => CategoryError::NotFound,
            },
        );
    }
    let cat = Category::first_where(Category::id.eq(cat_id) & Category::event_id.eq(event.id))
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    if cat.diarsipkan_pada.is_some() {
        return map_cat_err(
            is_inertia,
            CategoryError::Validation("status", "Kategori arsip tidak dapat diubah.".to_owned()),
        );
    }

    let bytes = input
        .file
        .bytes()
        .await
        .map_err(|e| laravel::Error::msg(format!("failed to read uploaded file: {e}")))?;

    let saved = match store_event_media(active.id, input.file.client_name(), &bytes, true).await {
        Ok(m) => m,
        Err(MediaError::Empty) => {
            return map_cat_err(
                is_inertia,
                CategoryError::Validation("file", "Berkas kosong.".to_owned()),
            );
        }
        Err(MediaError::TooLarge) => {
            return map_cat_err(
                is_inertia,
                CategoryError::Validation("file", "Ukuran gambar maksimal 2 MB.".to_owned()),
            );
        }
        Err(MediaError::UnsupportedFormat) => {
            return map_cat_err(
                is_inertia,
                CategoryError::Validation(
                    "file",
                    "Format gambar tidak didukung. Gunakan PNG, JPG, atau WebP.".to_owned(),
                ),
            );
        }
        Err(MediaError::Storage(msg)) => return Err(laravel::Error::msg(msg)),
    };

    let cid = cat_id as i64;
    let eid = event_id as i64;
    let mid = saved.id as i64;
    let now = laravel::now();
    let updated = laravel::db::query!(
        "UPDATE categories SET image_media_id = {mid}, updated_at = {now} WHERE id = {cid} AND event_id = {eid}"
    )
    .update()
    .await;

    if updated.is_err() {
        let _ = laravel::storage::delete(&saved.path).await;
        let _ = laravel::db::query!("DELETE FROM media_files WHERE id = {mid}")
            .delete()
            .await;
        return Err(laravel::Error::msg("failed to attach category image"));
    }

    if is_inertia {
        Ok(Redirect::back()
            .with("status", "Gambar kategori berhasil diunggah.")
            .into_response())
    } else {
        Ok(Response::new(Json(json!({
            "category_id": cat_id,
            "public_token": saved.public_token,
            "mime_type": saved.mime_type,
        }))))
    }
}
