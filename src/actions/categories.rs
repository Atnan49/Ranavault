use laravel::db::{self, Transaction};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::actions::activity::record_activity_tx;
use crate::actions::orders::{alasan_berbayar, isi_kategori, paket_aktif};
use crate::actions::events::{end_of_day_wib_utc, ensure_editable, load_org_event};
use crate::models::{Category, Event, PriceWave};

#[derive(Debug)]
pub enum CategoryError {
    NotFound,
    Validation(&'static str, String),
    Conflict(String),
    Database(String),
}

#[derive(Debug, Clone)]
pub struct CreateCategoryInput {
    pub nama: String,
    pub slug: Option<String>,
    pub jenis: String,
    pub anggota_min: i32,
    pub anggota_maks: i32,
    pub deskripsi: Option<String>,
    pub harga: i32,
    pub kuota: i32,
    pub buka_pada: Option<Timestamp>,
    pub tutup_pada: Option<Timestamp>,
    pub tenggat_karya: Option<Timestamp>,
    pub bobot_penilaian: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct UpdateCategoryInput {
    pub nama: String,
    pub jenis: String,
    pub anggota_min: i32,
    pub anggota_maks: i32,
    pub deskripsi: Option<String>,
    pub harga: i32,
    pub kuota: i32,
    pub buka_pada: Option<Timestamp>,
    pub tutup_pada: Option<Timestamp>,
    pub tenggat_karya: Option<Timestamp>,
    pub bobot_penilaian: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct CreatePriceWaveInput {
    pub nama: String,
    pub harga: i32,
    pub mulai_pada: Timestamp,
    pub berakhir_pada: Timestamp,
}

pub fn resolve_active_wave(waves: &[PriceWave], now: Timestamp) -> Option<&PriceWave> {
    waves
        .iter()
        .find(|w| now >= w.mulai_pada && now <= w.berakhir_pada)
}

pub fn slugify_category(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        "kategori".to_owned()
    } else {
        trimmed.chars().take(60).collect()
    }
}

fn validate_category_fields(
    event: &Event,
    nama: &str,
    jenis: &str,
    anggota_min: i32,
    anggota_maks: i32,
    harga: i32,
    kuota: i32,
    buka_pada: Option<Timestamp>,
    tutup_pada: Option<Timestamp>,
) -> Result<(), CategoryError> {
    if nama.trim().is_empty() || nama.trim().chars().count() > 100 {
        return Err(CategoryError::Validation(
            "nama",
            "Nama kategori wajib diisi (maksimal 100 karakter).".to_owned(),
        ));
    }
    if !matches!(jenis, "perorangan" | "tim") {
        return Err(CategoryError::Validation(
            "jenis",
            "Jenis peserta harus perorangan atau tim.".to_owned(),
        ));
    }
    if anggota_min < 1 || anggota_maks < anggota_min || anggota_maks > 20 {
        return Err(CategoryError::Validation(
            "anggota_maks",
            "Jumlah anggota minimal 1 dan maksimal tidak boleh lebih kecil dari minimal.".to_owned(),
        ));
    }
    if harga < 0 {
        return Err(CategoryError::Validation(
            "harga",
            "Harga tidak boleh bernilai negatif.".to_owned(),
        ));
    }
    if kuota < 1 {
        return Err(CategoryError::Validation(
            "kuota",
            "Kuota minimal 1 peserta/tim.".to_owned(),
        ));
    }
    if let (Some(open), Some(close)) = (buka_pada, tutup_pada)
        && close <= open
    {
        return Err(CategoryError::Validation(
            "tutup_pada",
            "Waktu tutup kategori harus setelah waktu buka.".to_owned(),
        ));
    }
    if let (Some(close), Some(end_date)) = (tutup_pada, event.tanggal_selesai) {
        let max_close = end_of_day_wib_utc(end_date);
        if close > max_close {
            return Err(CategoryError::Validation(
                "tutup_pada",
                format!("Waktu tutup kategori tidak boleh melewati tanggal selesai event ({end_date})."),
            ));
        }
    }
    Ok(())
}

fn map_event_err(err: crate::actions::events::EventActionError) -> CategoryError {
    match err {
        crate::actions::events::EventActionError::NotFound => CategoryError::NotFound,
        crate::actions::events::EventActionError::Validation(f, m) => CategoryError::Validation(f, m),
        crate::actions::events::EventActionError::Conflict(m) => CategoryError::Conflict(m),
        crate::actions::events::EventActionError::Forbidden(m)
        | crate::actions::events::EventActionError::ButuhPaket(m) => CategoryError::Conflict(m.to_owned()),
        crate::actions::events::EventActionError::Database(m) => CategoryError::Database(m),
    }
}

/// Lock the event and make sure a published free event stays within the free package.
async fn ensure_fits_package(
    tx: &mut Transaction<'_>,
    event_id: i64,
    replaced_category: Option<i64>,
    jenis: &str,
    kuota: i32,
) -> laravel::Result<Result<(), CategoryError>> {
    let Some(event) = db::query!(
        tx,
        "SELECT organization_id, status, paket FROM events WHERE id = {event_id} FOR NO KEY UPDATE"
    )
    .select_one()
    .await?
    else {
        return Ok(Err(CategoryError::NotFound));
    };
    let org_id: i64 = event.try_get("organization_id")?;
    let status: String = event.try_get("status")?;
    let paket: String = event.try_get("paket")?;
    if status == "draf" || paket != "gratis" {
        return Ok(Ok(()));
    }

    let (ada_tim, total_kuota) = isi_kategori(tx, event_id, replaced_category).await?;
    let Some((field, alasan)) =
        alasan_berbayar(ada_tim || jenis == "tim", total_kuota + i64::from(kuota))
    else {
        return Ok(Ok(()));
    };
    let Some(paket) = paket_aktif(tx, org_id, event_id).await? else {
        return Ok(Err(CategoryError::Validation(field, alasan.to_owned())));
    };
    let paket = paket.as_str();
    db::query!(tx, "UPDATE events SET paket = {paket} WHERE id = {event_id}")
        .update()
        .await?;
    Ok(Ok(()))
}

pub async fn create_category(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    input: CreateCategoryInput,
) -> Result<Category, CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let nama = input.nama.trim().to_owned();
    let jenis = input.jenis.trim().to_ascii_lowercase();
    let (anggota_min, anggota_maks) = if jenis == "perorangan" {
        (1, 1)
    } else {
        (input.anggota_min, input.anggota_maks)
    };
    validate_category_fields(
        &event,
        &nama,
        &jenis,
        anggota_min,
        anggota_maks,
        input.harga,
        input.kuota,
        input.buka_pada,
        input.tutup_pada,
    )?;

    let base_slug = slugify_category(input.slug.as_deref().unwrap_or(&nama));
    let mut slug = base_slug.clone();
    let mut attempt = 1u32;
    while Category::first_where(
        Category::event_id.eq(event_id) & Category::slug.eq(Some(slug.clone())),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .is_some()
    {
        attempt += 1;
        slug = format!("{base_slug}-{attempt}");
    }

    let deskripsi = input
        .deskripsi
        .map(|s| s.trim().chars().take(1000).collect::<String>())
        .filter(|s| !s.is_empty());
    let bobot_str = input
        .bobot_penilaian
        .as_ref()
        .map(|v| serde_json::to_string(v).unwrap_or_else(|_| "[]".to_owned()));
    let now = laravel::now();
    let eid = event_id as i64;
    let min_a = anggota_min;
    let max_a = anggota_maks;
    let harga = input.harga;
    let kuota = input.kuota;
    let buka = input.buka_pada;
    let tutup = input.tutup_pada;
    let tenggat = input.tenggat_karya;

    let tx_outcome = db::transaction(async |tx| {
        if let Err(err) = ensure_fits_package(tx, eid, None, &jenis, kuota).await? {
            return Ok(Err(err));
        }

        let row = db::query!(
            tx,
            "INSERT INTO categories (event_id, nama, slug, jenis, anggota_min, anggota_maks, deskripsi, harga, kuota, terisi, buka_pada, tutup_pada, tenggat_karya, bobot_penilaian, created_at, updated_at) VALUES ({eid}, {nama}, {slug}, {jenis}, {min_a}, {max_a}, {deskripsi}, {harga}, {kuota}, 0, {buka}, {tutup}, {tenggat}, {bobot_str}::jsonb, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("category insert returned no id"))?;
        let id: i64 = row.try_get("id")?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "category.created",
            "category",
            Some(id as u64),
            &format!("Kategori \"{nama}\" ditambahkan"),
            json!({ "event_id": event_id }),
        )
        .await?;

        Ok::<_, laravel::Error>(Ok(id as u64))
    })
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;
    let cat_id = tx_outcome?;

    Category::find(cat_id)
        .await
        .map_err(|e| CategoryError::Database(e.to_string()))?
        .ok_or(CategoryError::NotFound)
}

pub async fn update_category(
    org_id: u64,
    event_id: u64,
    category_id: u64,
    actor_user_id: u64,
    input: UpdateCategoryInput,
) -> Result<Category, CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let cat = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let nama = input.nama.trim().to_owned();
    let jenis = input.jenis.trim().to_ascii_lowercase();
    let (anggota_min, anggota_maks) = if jenis == "perorangan" {
        (1, 1)
    } else {
        (input.anggota_min, input.anggota_maks)
    };
    validate_category_fields(
        &event,
        &nama,
        &jenis,
        anggota_min,
        anggota_maks,
        input.harga,
        input.kuota,
        input.buka_pada,
        input.tutup_pada,
    )?;

    let deskripsi = input
        .deskripsi
        .map(|s| s.trim().chars().take(1000).collect::<String>())
        .filter(|s| !s.is_empty());
    let bobot_str = input
        .bobot_penilaian
        .as_ref()
        .map(|v| serde_json::to_string(v).unwrap_or_else(|_| "[]".to_owned()));
    let now = laravel::now();
    let cid = category_id as i64;
    let eid = event_id as i64;
    let min_a = anggota_min;
    let max_a = anggota_maks;
    let harga = input.harga;
    let kuota = input.kuota;
    let buka = input.buka_pada;
    let tutup = input.tutup_pada;
    let tenggat = input.tenggat_karya;

    // Lock the category row before checking kuota < terisi to prevent TOCTOU overbooking.
    let tx_outcome = db::transaction(async |tx| {
        if cat.diarsipkan_pada.is_none()
            && let Err(err) = ensure_fits_package(tx, eid, Some(cid), &jenis, kuota).await?
        {
            return Ok(Err(err));
        }

        let locked = db::query!(
            tx,
            "SELECT terisi FROM categories WHERE id = {cid} AND event_id = {eid} FOR UPDATE"
        )
        .select_one()
        .await?;
        let Some(row) = locked else {
            return Ok(Err(CategoryError::NotFound));
        };
        let terisi: i32 = row.try_get("terisi")?;
        if kuota < terisi {
            return Ok(Err(CategoryError::Validation(
                "kuota",
                format!("Kuota tidak boleh kurang dari jumlah terisi saat ini ({terisi})."),
            )));
        }

        db::query!(
            tx,
            "UPDATE categories SET nama = {nama}, jenis = {jenis}, anggota_min = {min_a}, anggota_maks = {max_a}, deskripsi = {deskripsi}, harga = {harga}, kuota = {kuota}, buka_pada = {buka}, tutup_pada = {tutup}, tenggat_karya = {tenggat}, bobot_penilaian = {bobot_str}::jsonb, updated_at = {now} WHERE id = {cid} AND event_id = {eid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "category.updated",
            "category",
            Some(category_id),
            &format!("Kategori \"{nama}\" diperbarui"),
            json!({ "event_id": event_id }),
        )
        .await?;

        Ok::<Result<(), CategoryError>, laravel::Error>(Ok(()))
    })
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;

    tx_outcome?;

    Category::find(category_id)
        .await
        .map_err(|e| CategoryError::Database(e.to_string()))?
        .ok_or(CategoryError::NotFound)
}

pub async fn archive_category(
    org_id: u64,
    event_id: u64,
    category_id: u64,
    actor_user_id: u64,
) -> Result<Category, CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let cat = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let now = laravel::now();
    let cid = category_id as i64;
    let eid = event_id as i64;
    let cat_nama = cat.nama;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE categories SET diarsipkan_pada = {now}, updated_at = {now} WHERE id = {cid} AND event_id = {eid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "category.archived",
            "category",
            Some(category_id),
            &format!("Kategori \"{cat_nama}\" diarsipkan"),
            json!({ "event_id": event_id }),
        )
        .await
    })
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;

    Category::find(category_id)
        .await
        .map_err(|e| CategoryError::Database(e.to_string()))?
        .ok_or(CategoryError::NotFound)
}

pub async fn delete_category(
    org_id: u64,
    event_id: u64,
    category_id: u64,
    actor_user_id: u64,
) -> Result<(), CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let cat = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let cid = category_id as i64;
    let eid = event_id as i64;
    let cat_nama = cat.nama;

    // Lock the category row inside the transaction to prevent TOCTOU ON DELETE CASCADE data loss.
    let tx_outcome = db::transaction(async |tx| {
        let locked = db::query!(
            tx,
            "SELECT id FROM categories WHERE id = {cid} AND event_id = {eid} FOR UPDATE"
        )
        .select_one()
        .await?;
        if locked.is_none() {
            return Ok(Err(CategoryError::NotFound));
        }

        let reg_row = db::query!(
            tx,
            "SELECT COUNT(*) AS cnt FROM registrations WHERE category_id = {cid}"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("count registrations failed"))?;
        let reg_cnt: i64 = reg_row.try_get("cnt")?;
        if reg_cnt > 0 {
            return Ok(Err(CategoryError::Conflict(
                "Kategori tidak dapat dihapus permanen karena sudah memiliki riwayat pendaftaran. Gunakan arsipkan.".to_owned(),
            )));
        }

        db::query!(
            tx,
            "DELETE FROM categories WHERE id = {cid} AND event_id = {eid}"
        )
        .delete()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "category.deleted",
            "category",
            Some(category_id),
            &format!("Kategori \"{cat_nama}\" dihapus"),
            json!({ "event_id": event_id }),
        )
        .await?;

        Ok::<Result<(), CategoryError>, laravel::Error>(Ok(()))
    })
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;

    tx_outcome?;

    Ok(())
}

pub async fn create_price_wave(
    org_id: u64,
    event_id: u64,
    category_id: u64,
    input: CreatePriceWaveInput,
) -> Result<PriceWave, CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let _cat = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let nama = input.nama.trim().to_owned();
    if nama.is_empty() || nama.chars().count() > 80 {
        return Err(CategoryError::Validation(
            "nama",
            "Nama gelombang wajib diisi (maksimal 80 karakter).".to_owned(),
        ));
    }
    if input.harga < 0 {
        return Err(CategoryError::Validation(
            "harga",
            "Harga gelombang tidak boleh negatif.".to_owned(),
        ));
    }
    if input.berakhir_pada <= input.mulai_pada {
        return Err(CategoryError::Validation(
            "berakhir_pada",
            "Waktu berakhir gelombang harus setelah waktu mulai.".to_owned(),
        ));
    }

    let cid = category_id as i64;
    let eid = event_id as i64;
    let harga = input.harga;
    let mulai = input.mulai_pada;
    let berakhir = input.berakhir_pada;
    let now = laravel::now();

    let tx_outcome = db::transaction(async |tx| {
        let locked = db::query!(
            tx,
            "SELECT id FROM categories WHERE id = {cid} AND event_id = {eid} FOR UPDATE"
        )
        .select_one()
        .await?;
        if locked.is_none() {
            return Ok(Err(CategoryError::NotFound));
        }

        let overlap = db::query!(
            tx,
            "SELECT nama FROM price_waves WHERE category_id = {cid} AND mulai_pada <= {berakhir} AND berakhir_pada >= {mulai} LIMIT 1"
        )
        .select_one()
        .await?;
        if let Some(row) = overlap {
            let other: String = row.try_get("nama")?;
            return Ok(Err(CategoryError::Validation(
                "mulai_pada",
                format!("Jadwal gelombang bertumpang tindih dengan \"{other}\"."),
            )));
        }

        let row = db::query!(
            tx,
            "INSERT INTO price_waves (category_id, nama, harga, mulai_pada, berakhir_pada, created_at, updated_at) VALUES ({cid}, {nama}, {harga}, {mulai}, {berakhir}, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("price wave insert returned no id"))?;
        let wid: i64 = row.try_get("id")?;
        Ok::<Result<u64, CategoryError>, laravel::Error>(Ok(wid as u64))
    })
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;

    let wid = tx_outcome?;

    PriceWave::find(wid)
        .await
        .map_err(|e| CategoryError::Database(e.to_string()))?
        .ok_or(CategoryError::NotFound)
}

pub async fn update_price_wave(
    org_id: u64,
    event_id: u64,
    category_id: u64,
    wave_id: u64,
    input: CreatePriceWaveInput,
) -> Result<PriceWave, CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let _cat = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let _wave = PriceWave::first_where(
        PriceWave::id.eq(wave_id) & PriceWave::category_id.eq(category_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let nama = input.nama.trim().to_owned();
    if nama.is_empty() || nama.chars().count() > 80 {
        return Err(CategoryError::Validation(
            "nama",
            "Nama gelombang wajib diisi (maksimal 80 karakter).".to_owned(),
        ));
    }
    if input.harga < 0 {
        return Err(CategoryError::Validation(
            "harga",
            "Harga gelombang tidak boleh negatif.".to_owned(),
        ));
    }
    if input.berakhir_pada <= input.mulai_pada {
        return Err(CategoryError::Validation(
            "berakhir_pada",
            "Waktu berakhir gelombang harus setelah waktu mulai.".to_owned(),
        ));
    }

    let wid = wave_id as i64;
    let cid = category_id as i64;
    let eid = event_id as i64;
    let harga = input.harga;
    let mulai = input.mulai_pada;
    let berakhir = input.berakhir_pada;
    let now = laravel::now();

    let tx_outcome = db::transaction(async |tx| {
        let locked = db::query!(
            tx,
            "SELECT id FROM categories WHERE id = {cid} AND event_id = {eid} FOR UPDATE"
        )
        .select_one()
        .await?;
        if locked.is_none() {
            return Ok(Err(CategoryError::NotFound));
        }

        let overlap = db::query!(
            tx,
            "SELECT nama FROM price_waves WHERE category_id = {cid} AND id <> {wid} AND mulai_pada <= {berakhir} AND berakhir_pada >= {mulai} LIMIT 1"
        )
        .select_one()
        .await?;
        if let Some(row) = overlap {
            let other: String = row.try_get("nama")?;
            return Ok(Err(CategoryError::Validation(
                "mulai_pada",
                format!("Jadwal gelombang bertumpang tindih dengan \"{other}\"."),
            )));
        }

        db::query!(
            tx,
            "UPDATE price_waves SET nama = {nama}, harga = {harga}, mulai_pada = {mulai}, berakhir_pada = {berakhir}, updated_at = {now} WHERE id = {wid} AND category_id = {cid}"
        )
        .update()
        .await?;
        Ok::<Result<(), CategoryError>, laravel::Error>(Ok(()))
    })
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;

    tx_outcome?;

    PriceWave::find(wave_id)
        .await
        .map_err(|e| CategoryError::Database(e.to_string()))?
        .ok_or(CategoryError::NotFound)
}

pub async fn delete_price_wave(
    org_id: u64,
    event_id: u64,
    category_id: u64,
    wave_id: u64,
) -> Result<(), CategoryError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let _cat = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?
    .ok_or(CategoryError::NotFound)?;

    let wid = wave_id as i64;
    let cid = category_id as i64;
    let affected = db::query!(
        "DELETE FROM price_waves WHERE id = {wid} AND category_id = {cid}"
    )
    .delete()
    .await
    .map_err(|e| CategoryError::Database(e.to_string()))?;
    if affected == 0 {
        return Err(CategoryError::NotFound);
    }
    Ok(())
}
