use laravel::db;
use laravel::time::civil::Date;
use laravel::time::tz::Offset;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::actions::activity::record_activity_tx;
use crate::actions::orders::{alasan_berbayar, isi_kategori, paket_aktif};
use crate::actions::subdomains::{SubdomainError, generate_draft_subdomain, validate_subdomain};
use crate::models::{BrandKit, Event, EventBranding, EventSection, Organization, Template};

pub const MAX_END_DATE_EXTENSION_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventPhase {
    Draft,
    Open,
    GraceReadOnly,
    Archived,
    Blocked,
}

impl EventPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draf",
            Self::Open => "buka",
            Self::GraceReadOnly => "tenggang",
            Self::Archived => "arsip",
            Self::Blocked => "diblokir",
        }
    }
}

#[derive(Debug)]
pub enum EventActionError {
    NotFound,
    Forbidden(&'static str),
    Validation(&'static str, String),
    Conflict(String),
    ButuhPaket(&'static str),
    Database(String),
}

pub fn wib_offset() -> Offset {
    Offset::constant(7)
}

pub fn wib_date(ts: Timestamp) -> Date {
    wib_offset().to_datetime(ts).date()
}

pub fn end_of_day_wib_utc(date: Date) -> Timestamp {
    let dt = date.at(23, 59, 59, 0);
    wib_offset()
        .to_timestamp(dt)
        .expect("valid WIB end-of-day timestamp")
}

pub fn compute_event_phase(event: &Event, now: Timestamp) -> EventPhase {
    match event.status.as_str() {
        "draf" => EventPhase::Draft,
        "selesai" => EventPhase::Archived,
        "diblokir" => EventPhase::Blocked,
        _ => {
            let Some(end_date) = event.tanggal_selesai else {
                return EventPhase::Open;
            };
            let end_utc = end_of_day_wib_utc(end_date);
            if now <= end_utc {
                return EventPhase::Open;
            }
            let grace = i64::from(event.grace_days.max(0));
            let grace_end_date = end_date.checked_add(grace.days()).unwrap_or(end_date);
            if now <= end_of_day_wib_utc(grace_end_date) {
                EventPhase::GraceReadOnly
            } else {
                EventPhase::Archived
            }
        }
    }
}

pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim();
    if s.len() != 7 || !s.starts_with('#') {
        return None;
    }
    let r = u8::from_str_radix(&s[1..3], 16).ok()?;
    let g = u8::from_str_radix(&s[3..5], 16).ok()?;
    let b = u8::from_str_radix(&s[5..7], 16).ok()?;
    Some((r, g, b))
}

fn linearize_channel(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * linearize_channel(rgb.0)
        + 0.7152 * linearize_channel(rgb.1)
        + 0.0722 * linearize_channel(rgb.2)
}

fn contrast_ratio(l1: f64, l2: f64) -> f64 {
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn contrast_text_for_hex(hex: &str) -> &'static str {
    let Some(rgb) = parse_hex_color(hex) else {
        return "#FFFFFF";
    };
    let bg_lum = relative_luminance(rgb);
    let white_ratio = contrast_ratio(bg_lum, 1.0);
    let dark_lum = relative_luminance((0x15, 0x17, 0x1A));
    let dark_ratio = contrast_ratio(bg_lum, dark_lum);
    if white_ratio >= dark_ratio {
        "#FFFFFF"
    } else {
        "#15171A"
    }
}

pub fn parse_date(raw: &str) -> Option<Date> {
    raw.trim().parse::<Date>().ok()
}

pub fn is_valid_font(font: &str) -> bool {
    matches!(font, "inter" | "geist" | "instrument_serif")
}

pub fn is_valid_jenis(jenis: &str) -> bool {
    matches!(jenis, "lomba" | "seminar" | "komunitas")
}

pub fn is_valid_mode_akses(mode: &str) -> bool {
    matches!(mode, "tanpa_akun" | "dengan_akun")
}

#[derive(Debug, Clone)]
pub struct CreateDraftInput {
    pub judul: String,
    pub jenis: String,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_mulai: Option<Date>,
    pub tanggal_selesai: Option<Date>,
    pub mode_akses_peserta: Option<String>,
}

pub async fn create_draft_event(
    org_id: u64,
    actor_user_id: u64,
    input: CreateDraftInput,
) -> Result<Event, EventActionError> {
    let judul = input.judul.trim().to_owned();
    if judul.is_empty() || judul.chars().count() > 140 {
        return Err(EventActionError::Validation(
            "judul",
            "Judul event wajib diisi (maksimal 140 karakter).".to_owned(),
        ));
    }
    let jenis = input.jenis.trim().to_ascii_lowercase();
    if !is_valid_jenis(&jenis) {
        return Err(EventActionError::Validation(
            "jenis",
            "Jenis event harus lomba, seminar, atau komunitas.".to_owned(),
        ));
    }
    if let (Some(start), Some(end)) = (input.tanggal_mulai, input.tanggal_selesai)
        && end < start
    {
        return Err(EventActionError::Validation(
            "tanggal_selesai",
            "Tanggal selesai tidak boleh sebelum tanggal mulai.".to_owned(),
        ));
    }
    let mode_akses = input
        .mode_akses_peserta
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if jenis == "lomba" {
                "dengan_akun".to_owned()
            } else {
                "tanpa_akun".to_owned()
            }
        });
    if !is_valid_mode_akses(&mode_akses) {
        return Err(EventActionError::Validation(
            "mode_akses_peserta",
            "Mode akses peserta tidak valid.".to_owned(),
        ));
    }

    let org = Organization::find(org_id)
        .await
        .map_err(|e| EventActionError::Database(e.to_string()))?
        .ok_or(EventActionError::NotFound)?;
    let brand_kit = BrandKit::first_where(BrandKit::organization_id.eq(org_id))
        .await
        .map_err(|e| EventActionError::Database(e.to_string()))?;

    let warna_utama = brand_kit
        .as_ref()
        .map(|b| b.warna_utama.clone())
        .unwrap_or_else(|| "#2F5BD8".to_owned());
    let font_pasangan = brand_kit
        .as_ref()
        .map(|b| b.font_pasangan.clone())
        .filter(|f| is_valid_font(f))
        .unwrap_or_else(|| "inter".to_owned());
    let nama_penyelenggara = brand_kit
        .as_ref()
        .and_then(|b| b.nama_penyelenggara.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| org.nama.clone());

    let deskripsi = clean_opt(input.deskripsi_singkat, 1000);
    let jadwal = clean_opt(input.jadwal_teks, 160);
    let lokasi = clean_opt(input.lokasi, 200);
    let info_bayar = org.info_pembayaran.clone();
    let now = laravel::now();
    let draft_sub = generate_draft_subdomain();

    let org_id_i64 = org_id as i64;
    let t_mulai = input.tanggal_mulai;
    let t_selesai = input.tanggal_selesai;

    let created_id: u64 = db::transaction(async |tx| {
        let row = db::query!(
            tx,
            "INSERT INTO events (organization_id, subdomain, judul, status, jenis, deskripsi_singkat, jadwal_teks, lokasi, tanggal_mulai, tanggal_selesai, grace_days, mode_akses_peserta, subdomain_terpilih, info_pembayaran, batas_bayar_jam, created_at, updated_at) VALUES ({org_id_i64}, {draft_sub}, {judul}, 'draf', {jenis}, {deskripsi}, {jadwal}, {lokasi}, {t_mulai}, {t_selesai}, 30, {mode_akses}, FALSE, {info_bayar}, 24, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("event insert returned no id"))?;
        let event_id: i64 = row.try_get("id")?;

        db::query!(
            tx,
            "INSERT INTO event_brandings (event_id, template_slug, nama_penyelenggara, warna_utama, font_pasangan, istilah_json, created_at, updated_at) VALUES ({event_id}, {jenis}, {nama_penyelenggara}, {warna_utama}, {font_pasangan}, '{{}}'::jsonb, {now}, {now})"
        )
        .statement()
        .await?;

        for (urutan, section_kind, empty_json) in [
            (0_i32, "linimasa", "[]"),
            (1_i32, "faq", "[]"),
            (2_i32, "kontak", "{}"),
        ] {
            db::query!(
                tx,
                "INSERT INTO event_sections (event_id, jenis, isi_json, urutan, tampil, created_at, updated_at) VALUES ({event_id}, {section_kind}, {empty_json}::jsonb, {urutan}, TRUE, {now}, {now})"
            )
            .statement()
            .await?;
        }

        for (urutan, label, field_kind) in [
            (0_i32, "Nama lengkap", "teks_pendek"),
            (1_i32, "Email", "teks_pendek"),
        ] {
            db::query!(
                tx,
                "INSERT INTO form_fields (event_id, label, jenis, wajib, opsi_json, urutan, is_system, created_at, updated_at) VALUES ({event_id}, {label}, {field_kind}, TRUE, '[]'::jsonb, {urutan}, TRUE, {now}, {now})"
            )
            .statement()
            .await?;
        }

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.created",
            "event",
            Some(event_id as u64),
            &format!("Draf event \"{judul}\" dibuat"),
            json!({ "jenis": jenis }),
        )
        .await?;

        Ok::<u64, laravel::Error>(event_id as u64)
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    Event::find(created_id)
        .await
        .map_err(|e| EventActionError::Database(e.to_string()))?
        .ok_or(EventActionError::NotFound)
}

#[derive(Debug, Clone)]
pub struct UpdateBasicsInput {
    pub judul: String,
    pub jenis: String,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_mulai: Option<Date>,
    pub tanggal_selesai: Option<Date>,
    pub mode_akses_peserta: Option<String>,
}

pub async fn update_event_basics(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    input: UpdateBasicsInput,
) -> Result<Event, EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let judul = input.judul.trim().to_owned();
    if judul.is_empty() || judul.chars().count() > 140 {
        return Err(EventActionError::Validation(
            "judul",
            "Judul event wajib diisi (maksimal 140 karakter).".to_owned(),
        ));
    }

    let jenis = input.jenis.trim().to_ascii_lowercase();
    if !is_valid_jenis(&jenis) {
        return Err(EventActionError::Validation(
            "jenis",
            "Jenis event harus lomba, seminar, atau komunitas.".to_owned(),
        ));
    }

    if event.status == "terbit" && jenis != event.jenis {
        return Err(EventActionError::Validation(
            "jenis",
            "Jenis event tidak dapat diubah setelah diterbitkan.".to_owned(),
        ));
    }

    let start = input.tanggal_mulai.or(event.tanggal_mulai);
    let end = input.tanggal_selesai.or(event.tanggal_selesai);
    if let (Some(s), Some(e)) = (start, end)
        && e < s
    {
        return Err(EventActionError::Validation(
            "tanggal_selesai",
            "Tanggal selesai tidak boleh sebelum tanggal mulai.".to_owned(),
        ));
    }
    validate_end_date_extension(&event, end)?;
    validate_end_date_against_categories(event.id, end).await?;

    let mode_akses = input
        .mode_akses_peserta
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| event.mode_akses_peserta.clone());
    if !is_valid_mode_akses(&mode_akses) {
        return Err(EventActionError::Validation(
            "mode_akses_peserta",
            "Mode akses peserta tidak valid.".to_owned(),
        ));
    }

    let deskripsi = if input.deskripsi_singkat.is_some() {
        clean_opt(input.deskripsi_singkat, 1000)
    } else {
        event.deskripsi_singkat.clone()
    };
    let jadwal = if input.jadwal_teks.is_some() {
        clean_opt(input.jadwal_teks, 160)
    } else {
        event.jadwal_teks.clone()
    };
    let lokasi = if input.lokasi.is_some() {
        clean_opt(input.lokasi, 200)
    } else {
        event.lokasi.clone()
    };

    let now = laravel::now();
    let eid = event_id as i64;
    let oid = org_id as i64;
    let is_draft = event.status == "draf";

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE events SET judul = {judul}, jenis = {jenis}, deskripsi_singkat = {deskripsi}, jadwal_teks = {jadwal}, lokasi = {lokasi}, tanggal_mulai = {start}, tanggal_selesai = {end}, mode_akses_peserta = {mode_akses}, updated_at = {now} WHERE id = {eid} AND organization_id = {oid}"
        )
        .update()
        .await?;

        if is_draft && jenis != event.jenis {
            db::query!(
                tx,
                "UPDATE event_brandings SET template_slug = {jenis}, updated_at = {now} WHERE event_id = {eid}"
            )
            .update()
            .await?;
        }

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.basics_updated",
            "event",
            Some(event_id),
            &format!("Info dasar event \"{judul}\" diperbarui"),
            json!({ "jenis": jenis }),
        )
        .await
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    load_org_event(org_id, event_id).await
}

#[derive(Debug, Clone)]
pub struct UpdateIdentityInput {
    pub subdomain: String,
    pub template_slug: String,
    pub nama_penyelenggara: Option<String>,
    pub warna_utama: String,
    pub font_pasangan: String,
}

pub async fn update_event_identity(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    input: UpdateIdentityInput,
) -> Result<Event, EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let raw_sub = input.subdomain.trim().to_ascii_lowercase();
    let normalized_sub = if event.status == "terbit" && raw_sub == event.subdomain {
        event.subdomain.clone()
    } else {
        match validate_subdomain(&raw_sub) {
            Ok(s) => s,
            Err(SubdomainError::InvalidFormat) => {
                return Err(EventActionError::Validation(
                    "subdomain",
                    "Subdomain hanya boleh huruf kecil, angka, dan tanda hubung (3 hingga 40 karakter).".to_owned(),
                ));
            }
            Err(SubdomainError::Reserved) => {
                return Err(EventActionError::Validation(
                    "subdomain",
                    "Subdomain ini dilindungi sistem dan tidak dapat dipakai.".to_owned(),
                ));
            }
        }
    };

    if event.status == "terbit" && normalized_sub != event.subdomain {
        return Err(EventActionError::Validation(
            "subdomain",
            "Subdomain terkunci permanen setelah event diterbitkan.".to_owned(),
        ));
    }

    if event.status == "draf" {
        let taken = Event::first_where(
            Event::subdomain.eq(&normalized_sub) & Event::id.ne(event_id),
        )
        .await
        .map_err(|e| EventActionError::Database(e.to_string()))?
        .is_some();
        if taken {
            return Err(EventActionError::Validation(
                "subdomain",
                "Subdomain sudah digunakan event lain.".to_owned(),
            ));
        }
    }

    let template_slug = input.template_slug.trim().to_ascii_lowercase();
    let template_exists = Template::first_where(Template::slug.eq(&template_slug))
        .await
        .map_err(|e| EventActionError::Database(e.to_string()))?
        .is_some();
    if !template_exists {
        return Err(EventActionError::Validation(
            "template_slug",
            "Template tidak ditemukan.".to_owned(),
        ));
    }

    let warna = input.warna_utama.trim().to_owned();
    if parse_hex_color(&warna).is_none() {
        return Err(EventActionError::Validation(
            "warna_utama",
            "Gunakan format warna hex seperti #2F5BD8.".to_owned(),
        ));
    }

    let font = input.font_pasangan.trim().to_ascii_lowercase();
    if !is_valid_font(&font) {
        return Err(EventActionError::Validation(
            "font_pasangan",
            "Pilihan font yang didukung: inter, geist, atau instrument_serif.".to_owned(),
        ));
    }

    let penyelenggara = clean_opt(input.nama_penyelenggara, 160);
    let now = laravel::now();
    let eid = event_id as i64;
    let oid = org_id as i64;

    let res = db::transaction(async |tx| {
        if event.status == "draf" {
            db::query!(
                tx,
                "UPDATE events SET subdomain = {normalized_sub}, subdomain_terpilih = TRUE, updated_at = {now} WHERE id = {eid} AND organization_id = {oid}"
            )
            .update()
            .await?;
        }

        db::query!(
            tx,
            "INSERT INTO event_brandings (event_id, template_slug, nama_penyelenggara, warna_utama, font_pasangan, istilah_json, created_at, updated_at) VALUES ({eid}, {template_slug}, {penyelenggara}, {warna}, {font}, '{{}}'::jsonb, {now}, {now}) ON CONFLICT (event_id) DO UPDATE SET template_slug = EXCLUDED.template_slug, nama_penyelenggara = EXCLUDED.nama_penyelenggara, warna_utama = EXCLUDED.warna_utama, font_pasangan = EXCLUDED.font_pasangan, updated_at = EXCLUDED.updated_at"
        )
        .statement()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.identity_updated",
            "event",
            Some(event_id),
            "Identitas portal event diperbarui",
            json!({ "subdomain": normalized_sub, "template_slug": template_slug }),
        )
        .await
    })
    .await;

    if let Err(err) = res {
        if db::is_unique_violation(&err) {
            return Err(EventActionError::Validation(
                "subdomain",
                "Subdomain sudah digunakan event lain.".to_owned(),
            ));
        }
        return Err(EventActionError::Database(err.to_string()));
    }

    load_org_event(org_id, event_id).await
}

#[derive(Debug, Clone)]
pub struct UpdatePaymentInput {
    pub bank_nama: Option<String>,
    pub rekening_nomor: Option<String>,
    pub rekening_atas_nama: Option<String>,
    pub info_pembayaran: Option<String>,
    pub batas_bayar_jam: i32,
}

pub async fn update_event_payment(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    input: UpdatePaymentInput,
) -> Result<Event, EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    if !matches!(input.batas_bayar_jam, 12 | 24 | 48) {
        return Err(EventActionError::Validation(
            "batas_bayar_jam",
            "Batas waktu pembayaran hanya boleh 12, 24, atau 48 jam.".to_owned(),
        ));
    }

    let bank = clean_opt(input.bank_nama, 80);
    let rek = clean_opt(input.rekening_nomor, 60);
    let atas_nama = clean_opt(input.rekening_atas_nama, 120);
    let info = clean_opt(input.info_pembayaran, 2000);
    let batas = input.batas_bayar_jam;
    let now = laravel::now();
    let eid = event_id as i64;
    let oid = org_id as i64;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE events SET bank_nama = {bank}, rekening_nomor = {rek}, rekening_atas_nama = {atas_nama}, info_pembayaran = {info}, batas_bayar_jam = {batas}, updated_at = {now} WHERE id = {eid} AND organization_id = {oid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.payment_updated",
            "event",
            Some(event_id),
            "Pengaturan pembayaran event diperbarui",
            json!({ "batas_bayar_jam": batas }),
        )
        .await
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    load_org_event(org_id, event_id).await
}

pub async fn update_event_sections(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    linimasa: Value,
    faq: Value,
    kontak: Value,
    tampil_linimasa: bool,
    tampil_faq: bool,
    tampil_kontak: bool,
) -> Result<(), EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let lin_str = serde_json::to_string(&linimasa).unwrap_or_else(|_| "[]".to_owned());
    let faq_str = serde_json::to_string(&faq).unwrap_or_else(|_| "[]".to_owned());
    let kon_str = serde_json::to_string(&kontak).unwrap_or_else(|_| "{}".to_owned());
    let now = laravel::now();
    let eid = event_id as i64;

    db::transaction(async |tx| {
        for (urutan, kind, body, tampil) in [
            (0_i32, "linimasa", lin_str, tampil_linimasa),
            (1_i32, "faq", faq_str, tampil_faq),
            (2_i32, "kontak", kon_str, tampil_kontak),
        ] {
            db::query!(
                tx,
                "INSERT INTO event_sections (event_id, jenis, isi_json, urutan, tampil, created_at, updated_at) VALUES ({eid}, {kind}, {body}::jsonb, {urutan}, {tampil}, {now}, {now}) ON CONFLICT (event_id, jenis) DO UPDATE SET isi_json = EXCLUDED.isi_json, tampil = EXCLUDED.tampil, updated_at = EXCLUDED.updated_at"
            )
            .statement()
            .await?;

            // Keep Studio live visibility flag aligned when editing sections from Ringkasan.
            let tampil_json = if tampil { "true" } else { "false" };
            db::query!(
                tx,
                "UPDATE event_brandings
                 SET section_styles_json = jsonb_set(
                     COALESCE(section_styles_json, '{{}}'::jsonb),
                     ARRAY[{kind}::text, 'tampil'::text],
                     {tampil_json}::jsonb,
                     true
                 ),
                 updated_at = {now}
                 WHERE event_id = {eid}
                   AND jsonb_typeof(COALESCE(section_styles_json, '{{}}'::jsonb)) = 'object'
                   AND jsonb_exists(section_styles_json, {kind})"
            )
            .update()
            .await?;
        }

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.sections_updated",
            "event",
            Some(event_id),
            "Bagian linimasa, FAQ, dan kontak diperbarui",
            json!({}),
        )
        .await
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    Ok(())
}

#[derive(Debug, Clone)]
pub struct UpdateSettingsInput {
    pub judul: Option<String>,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_selesai: Option<Date>,
    pub mode_akses_peserta: Option<String>,
}

pub async fn update_event_settings(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    input: UpdateSettingsInput,
) -> Result<Event, EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let judul = match input.judul {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() || trimmed.chars().count() > 140 {
                return Err(EventActionError::Validation(
                    "judul",
                    "Judul event wajib diisi (maksimal 140 karakter).".to_owned(),
                ));
            }
            trimmed
        }
        None => event.judul.clone(),
    };
    let end = input.tanggal_selesai.or(event.tanggal_selesai);
    if let (Some(start), Some(e)) = (event.tanggal_mulai, end)
        && e < start
    {
        return Err(EventActionError::Validation(
            "tanggal_selesai",
            "Tanggal selesai tidak boleh sebelum tanggal mulai.".to_owned(),
        ));
    }
    validate_end_date_extension(&event, end)?;
    validate_end_date_against_categories(event.id, end).await?;

    let mode_akses = input
        .mode_akses_peserta
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| event.mode_akses_peserta.clone());
    if !is_valid_mode_akses(&mode_akses) {
        return Err(EventActionError::Validation(
            "mode_akses_peserta",
            "Mode akses peserta tidak valid.".to_owned(),
        ));
    }

    let deskripsi = if input.deskripsi_singkat.is_some() {
        clean_opt(input.deskripsi_singkat, 1000)
    } else {
        event.deskripsi_singkat.clone()
    };
    let jadwal = if input.jadwal_teks.is_some() {
        clean_opt(input.jadwal_teks, 160)
    } else {
        event.jadwal_teks.clone()
    };
    let lokasi = if input.lokasi.is_some() {
        clean_opt(input.lokasi, 200)
    } else {
        event.lokasi.clone()
    };

    let now = laravel::now();
    let eid = event_id as i64;
    let oid = org_id as i64;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE events SET judul = {judul}, deskripsi_singkat = {deskripsi}, jadwal_teks = {jadwal}, lokasi = {lokasi}, tanggal_selesai = {end}, mode_akses_peserta = {mode_akses}, updated_at = {now} WHERE id = {eid} AND organization_id = {oid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.settings_updated",
            "event",
            Some(event_id),
            "Pengaturan event diperbarui",
            json!({}),
        )
        .await
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    load_org_event(org_id, event_id).await
}

pub async fn publish_event(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    email_verified: bool,
) -> Result<Event, EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    if !email_verified {
        return Err(EventActionError::Forbidden(
            "Verifikasi email Anda terlebih dahulu sebelum menerbitkan event.",
        ));
    }
    if event.status != "draf" {
        return Err(EventActionError::Validation(
            "status",
            "Hanya event berstatus draf yang dapat diterbitkan.".to_owned(),
        ));
    }
    if !event.subdomain_terpilih {
        return Err(EventActionError::Validation(
            "subdomain",
            "Pilih dan simpan subdomain portal pada Langkah 2 sebelum menerbitkan.".to_owned(),
        ));
    }
    if validate_subdomain(&event.subdomain).is_err() {
        return Err(EventActionError::Validation(
            "subdomain",
            "Subdomain belum valid atau termasuk nama yang dilindungi.".to_owned(),
        ));
    }
    let (Some(start), Some(end)) = (event.tanggal_mulai, event.tanggal_selesai) else {
        return Err(EventActionError::Validation(
            "tanggal_selesai",
            "Tanggal mulai dan tanggal selesai wajib diisi sebelum menerbitkan.".to_owned(),
        ));
    };
    if end < start {
        return Err(EventActionError::Validation(
            "tanggal_selesai",
            "Tanggal selesai tidak boleh sebelum tanggal mulai.".to_owned(),
        ));
    }

    let eid = event_id as i64;
    let oid = org_id as i64;
    let active_cats_row = db::query!(
        "SELECT COUNT(*) AS cnt FROM categories WHERE event_id = {eid} AND diarsipkan_pada IS NULL AND kuota >= 1"
    )
    .select_one()
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?
    .ok_or_else(|| EventActionError::Database("count categories failed".to_owned()))?;
    let active_cats: i64 = active_cats_row
        .try_get("cnt")
        .map_err(|e| EventActionError::Database(e.to_string()))?;
    if active_cats < 1 {
        return Err(EventActionError::Validation(
            "kategori",
            "Tambahkan minimal satu kategori aktif dengan kuota minimal 1 sebelum menerbitkan.".to_owned(),
        ));
    }

    let now = laravel::now();
    let tx_outcome = db::transaction(async |tx| {
        // Category changes take the same lock, so the package check holds until publishing commits.
        db::query!(tx, "SELECT id FROM events WHERE id = {eid} FOR NO KEY UPDATE")
            .select_one()
            .await?;
        let paket = paket_aktif(tx, oid, eid).await?;
        let (ada_tim, total_kuota) = isi_kategori(tx, eid, None).await?;
        if paket.is_none()
            && let Some((_, alasan)) = alasan_berbayar(ada_tim, total_kuota)
        {
            return Ok(Err(EventActionError::ButuhPaket(alasan)));
        }
        let paket = paket.map_or("gratis", |paket| paket.as_str());

        let affected = db::query!(
            tx,
            "UPDATE events SET status = 'terbit', paket = {paket}, original_end_date = {end}, published_at = {now}, updated_at = {now} WHERE id = {eid} AND organization_id = {oid} AND status = 'draf'"
        )
        .update()
        .await?;

        if affected == 1 {
            record_activity_tx(
                tx,
                Some(org_id),
                Some(actor_user_id),
                "event.published",
                "event",
                Some(event_id),
                &format!("Event \"{}\" diterbitkan ke subdomain {}", event.judul, event.subdomain),
                json!({ "subdomain": event.subdomain, "original_end_date": end.to_string() }),
            )
            .await?;
        }

        Ok::<_, laravel::Error>(Ok(affected))
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    if tx_outcome? == 0 {
        return Err(EventActionError::Validation(
            "status",
            "Hanya event berstatus draf yang dapat diterbitkan.".to_owned(),
        ));
    }

    load_org_event(org_id, event_id).await
}

pub async fn archive_event(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
) -> Result<Event, EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    if event.status == "selesai" {
        return Ok(event);
    }
    if event.status == "diblokir" {
        return Err(EventActionError::Validation(
            "status",
            "Event yang diblokir tidak dapat diarsipkan.".to_owned(),
        ));
    }

    let now = laravel::now();
    let eid = event_id as i64;
    let oid = org_id as i64;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE events SET status = 'selesai', updated_at = {now} WHERE id = {eid} AND organization_id = {oid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.archived",
            "event",
            Some(event_id),
            &format!("Event \"{}\" ditutup dan diarsipkan", event.judul),
            json!({}),
        )
        .await
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    load_org_event(org_id, event_id).await
}

pub async fn delete_draft_event(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
) -> Result<(), EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    if event.status != "draf" {
        return Err(EventActionError::Conflict(
            "Hanya event berstatus draf yang dapat dihapus.".to_owned(),
        ));
    }
    let eid = event_id as i64;
    let oid = org_id as i64;
    let judul = event.judul;

    // Lock the event row inside the transaction to prevent TOCTOU race with concurrent registrations.
    let tx_outcome = db::transaction(async |tx| {
        let locked = db::query!(
            tx,
            "SELECT status FROM events WHERE id = {eid} AND organization_id = {oid} FOR UPDATE"
        )
        .select_one()
        .await?;
        let Some(row) = locked else {
            return Ok(Err(EventActionError::NotFound));
        };
        let status: String = row.try_get("status")?;
        if status != "draf" {
            return Ok(Err(EventActionError::Conflict(
                "Hanya event berstatus draf yang dapat dihapus.".to_owned(),
            )));
        }

        let reg_row = db::query!(
            tx,
            "SELECT COUNT(*) AS cnt FROM registrations WHERE event_id = {eid}"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("registration count failed"))?;
        let reg_count: i64 = reg_row.try_get("cnt")?;
        if reg_count > 0 {
            return Ok(Err(EventActionError::Conflict(
                "Event tidak dapat dihapus karena sudah memiliki data pendaftaran.".to_owned(),
            )));
        }

        let is_production = laravel::config()
            .section::<crate::config::Midtrans>()
            .is_production;
        let ada_pesanan = db::query!(
            tx,
            "SELECT id FROM orders WHERE event_id = {eid} AND is_production = {is_production} AND (status = 'menunggu' OR (status = 'lunas' AND paket = 'per_event')) LIMIT 1"
        )
        .select_one()
        .await?
        .is_some();
        if ada_pesanan {
            return Ok(Err(EventActionError::Conflict(
                "Event tidak dapat dihapus karena memiliki pembayaran paket yang lunas atau masih menunggu.".to_owned(),
            )));
        }

        db::query!(
            tx,
            "DELETE FROM events WHERE id = {eid} AND organization_id = {oid} AND status = 'draf'"
        )
        .delete()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "event.deleted",
            "event",
            Some(event_id),
            &format!("Draf event \"{judul}\" dihapus"),
            json!({}),
        )
        .await?;

        Ok::<Result<(), EventActionError>, laravel::Error>(Ok(()))
    })
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;

    tx_outcome?;

    Ok(())
}

pub async fn attach_event_media(
    org_id: u64,
    event_id: u64,
    slot: &str,
    media_id: u64,
) -> Result<(), EventActionError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let expect_public = slot != "qris";
    let owns_media = crate::models::MediaFile::first_where(
        crate::models::MediaFile::id.eq(media_id)
            & crate::models::MediaFile::organization_id.eq(org_id)
            & crate::models::MediaFile::is_public.eq(expect_public),
    )
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?
    .is_some();
    if !owns_media {
        return Err(EventActionError::NotFound);
    }

    let eid = event_id as i64;
    let oid = org_id as i64;
    let mid = media_id as i64;
    let now = laravel::now();

    match slot {
        "logo" => {
            db::query!(
                "INSERT INTO event_brandings (event_id, template_slug, logo_media_id, istilah_json, created_at, updated_at) VALUES ({eid}, (SELECT jenis FROM events WHERE id = {eid}), {mid}, '{{}}'::jsonb, {now}, {now}) ON CONFLICT (event_id) DO UPDATE SET logo_media_id = EXCLUDED.logo_media_id, updated_at = EXCLUDED.updated_at"
            )
            .statement()
            .await
            .map_err(|e| EventActionError::Database(e.to_string()))?;
        }
        "poster" => {
            db::query!(
                "INSERT INTO event_brandings (event_id, template_slug, poster_media_id, istilah_json, created_at, updated_at) VALUES ({eid}, (SELECT jenis FROM events WHERE id = {eid}), {mid}, '{{}}'::jsonb, {now}, {now}) ON CONFLICT (event_id) DO UPDATE SET poster_media_id = EXCLUDED.poster_media_id, updated_at = EXCLUDED.updated_at"
            )
            .statement()
            .await
            .map_err(|e| EventActionError::Database(e.to_string()))?;
        }
        "qris" => {
            db::query!(
                "UPDATE events SET qris_media_id = {mid}, updated_at = {now} WHERE id = {eid} AND organization_id = {oid}"
            )
            .update()
            .await
            .map_err(|e| EventActionError::Database(e.to_string()))?;
        }
        _ => {
            return Err(EventActionError::Validation(
                "slot",
                "Slot media harus logo, poster, atau qris.".to_owned(),
            ));
        }
    }

    Ok(())
}

pub async fn load_org_event(org_id: u64, event_id: u64) -> Result<Event, EventActionError> {
    Event::first_where(Event::id.eq(event_id) & Event::organization_id.eq(org_id))
        .await
        .map_err(|e| EventActionError::Database(e.to_string()))?
        .ok_or(EventActionError::NotFound)
}

pub fn ensure_editable(event: &Event) -> Result<(), EventActionError> {
    if matches!(event.status.as_str(), "selesai" | "diblokir") {
        return Err(EventActionError::Validation(
            "status",
            "Event yang sudah selesai atau diblokir bersifat baca saja.".to_owned(),
        ));
    }
    Ok(())
}

pub fn validate_end_date_extension(event: &Event, new_end: Option<Date>) -> Result<(), EventActionError> {
    if event.status != "terbit" {
        return Ok(());
    }
    if let (Some(orig), Some(candidate)) = (event.original_end_date, new_end) {
        let max_end = orig
            .checked_add(MAX_END_DATE_EXTENSION_DAYS.days())
            .unwrap_or(orig);
        if candidate > max_end {
            return Err(EventActionError::Validation(
                "tanggal_selesai",
                format!(
                    "Tanggal selesai hanya dapat diperpanjang maksimal {MAX_END_DATE_EXTENSION_DAYS} hari dari tanggal selesai awal ({orig})."
                ),
            ));
        }
    }
    Ok(())
}

pub async fn validate_end_date_against_categories(
    event_id: u64,
    new_end: Option<Date>,
) -> Result<(), EventActionError> {
    let Some(end) = new_end else {
        return Ok(());
    };
    let eid = event_id as i64;
    let max_close = end_of_day_wib_utc(end);
    let conflict = db::query!(
        "SELECT nama FROM categories
         WHERE event_id = {eid}
           AND diarsipkan_pada IS NULL
           AND tutup_pada IS NOT NULL
           AND tutup_pada > {max_close}
         LIMIT 1"
    )
    .select_one()
    .await
    .map_err(|e| EventActionError::Database(e.to_string()))?;
    if let Some(row) = conflict {
        let nama: String = row.try_get("nama").unwrap_or_default();
        return Err(EventActionError::Validation(
            "tanggal_selesai",
            format!(
                "Tanggal selesai tidak boleh lebih awal dari jadwal tutup pendaftaran kategori \"{nama}\"."
            ),
        ));
    }
    Ok(())
}

fn clean_opt(value: Option<String>, max_chars: usize) -> Option<String> {
    value
        .map(|s| s.trim().chars().take(max_chars).collect::<String>())
        .filter(|s| !s.is_empty())
}

pub async fn load_event_summary_payload(
    event: &Event,
) -> laravel::Result<(Option<EventBranding>, Vec<EventSection>, Vec<Template>, Option<String>, Option<String>, Option<String>)> {
    let branding = EventBranding::first_where(EventBranding::event_id.eq(event.id)).await?;
    let sections = EventSection::query()
        .filter(EventSection::event_id.eq(event.id))
        .order_by(EventSection::urutan.asc())
        .get()
        .await?;
    let templates = Template::query().order_by(Template::id.asc()).get().await?;

    let mut logo_token = None;
    let mut poster_token = None;
    let mut qris_token = None;

    if let Some(ref b) = branding {
        if let Some(id) = b.logo_media_id {
            logo_token = crate::models::MediaFile::find(id)
                .await?
                .map(|m| m.public_token);
        }
        if let Some(id) = b.poster_media_id {
            poster_token = crate::models::MediaFile::find(id)
                .await?
                .map(|m| m.public_token);
        }
    }
    if let Some(id) = event.qris_media_id {
        qris_token = crate::models::MediaFile::find(id)
            .await?
            .map(|m| m.public_token);
    }

    Ok((branding, sections, templates, logo_token, poster_token, qris_token))
}
