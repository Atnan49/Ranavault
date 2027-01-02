use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use laravel::storage;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::actions::activity::record_activity_tx;
use crate::actions::announcements::is_valid_simple_email;
use crate::actions::categories::resolve_active_wave;
use crate::actions::events::{EventPhase, compute_event_phase};
use crate::actions::payments::{MAX_PROOF_BYTES, sniff_allowed_mime};
use crate::models::{Category, Event, FormField, PriceWave, Registration};

pub use crate::jobs::format_wib_ts as format_wib_timestamp;

#[derive(Debug, Clone)]
pub struct ReserveSeatInput {
    pub event_id: u64,
    pub category_id: u64,
    pub idempotency_key: String,
    pub nama: String,
    pub email: String,
    pub ttl_minutes: i64,
}

#[derive(Debug, Clone)]
pub struct TeamMemberInput {
    pub nama: String,
    pub email: String,
    pub whatsapp: String,
}

#[derive(Debug, Clone)]
pub struct AnswerFileUpload {
    pub original_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct FullRegistrationInput {
    pub event_id: u64,
    pub category_id: u64,
    pub idempotency_key: String,
    pub nama: String,
    pub email: String,
    pub whatsapp: String,
    pub asal_instansi: String,
    pub nama_tim: Option<String>,
    pub members: Vec<TeamMemberInput>,
    pub answers_text: BTreeMap<u64, String>,
    pub answers_multi: BTreeMap<u64, Vec<String>>,
    pub answers_files: BTreeMap<u64, AnswerFileUpload>,
    pub persetujuan_data: bool,
    pub di_bawah_umur: bool,
    pub persetujuan_wali: bool,
    pub nama_wali: Option<String>,
    pub ttl_minutes: i64,
    pub authenticated_participant_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct ReserveResult {
    pub registration: Registration,
    pub created: bool,
}

#[derive(Debug)]
pub enum ReserveError {
    NotFound,
    QuotaFull,
    RegistrationClosed,
    IdempotencyConflict,
    Database(String),
}

#[derive(Debug)]
pub enum FullRegisterError {
    NotFound,
    QuotaFull,
    RegistrationClosed,
    IdempotencyConflict,
    Validation(BTreeMap<String, String>),
    Database(String),
}

const SAFE_ALNUM: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

pub fn generate_status_token() -> String {
    laravel::str::random(43)
}

pub fn generate_registration_number(subdomain: &str, year: i32) -> String {
    let mut prefix: String = subdomain
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(4)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if prefix.len() < 2 {
        prefix = "RV".to_owned();
    }
    let entropy = laravel::str::random(16);
    let digest = Sha256::digest(entropy.as_bytes());
    let mut code = String::with_capacity(5);
    for b in digest.iter().take(5) {
        code.push(SAFE_ALNUM[(*b as usize) % SAFE_ALNUM.len()] as char);
    }
    format!("{prefix}-{year}-{code}")
}

fn generate_kode_unik() -> i32 {
    let entropy = laravel::str::random(16);
    let digest = Sha256::digest(entropy.as_bytes());
    let n = u16::from_be_bytes([digest[0], digest[1]]);
    ((n % 999) + 1) as i32
}

fn sanitize_original_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("berkas");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .take(160)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "berkas".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn is_valid_whatsapp(raw: &str) -> bool {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    (8..=16).contains(&digits.len())
}

fn current_wib_year(ts: Timestamp) -> i32 {
    let wib = ts + 7.hours();
    let s = wib.to_string();
    s.get(0..4).and_then(|y| y.parse().ok()).unwrap_or(2027)
}

enum TxOutcome {
    Created(Registration),
    Existing(Registration),
    NotFound,
    QuotaFull,
    RegistrationClosed,
    IdempotencyConflict,
}

const DUPLICATE_ROLLBACK_MARKER: &str = "__ranavault_idempotent_duplicate__";

fn check_existing(existing: Registration, category_id: u64) -> TxOutcome {
    if existing.category_id == category_id {
        TxOutcome::Existing(existing)
    } else {
        TxOutcome::IdempotencyConflict
    }
}

pub async fn reserve_seat(input: ReserveSeatInput) -> Result<ReserveResult, ReserveError> {
    let event_id = input.event_id;
    let category_id = input.category_id;
    let idempotency_key = input.idempotency_key.trim().to_owned();
    let nama = input.nama.trim().to_owned();
    let email = input.email.trim().to_ascii_lowercase();
    let now = laravel::now();
    let now_ts = now.timestamp();
    let kedaluwarsa_pada = now.clone() + input.ttl_minutes.minutes();

    let tx_result: laravel::Result<TxOutcome> = db::transaction(async |tx| {
        if let Some(existing) = Registration::first_where(
            Registration::event_id.eq(event_id)
                & Registration::idempotency_key.eq(&idempotency_key),
        )
        .await?
        {
            return Ok(check_existing(existing, category_id));
        }

        let Some(event) = Event::find(event_id).await? else {
            return Ok(TxOutcome::NotFound);
        };
        if matches!(
            compute_event_phase(&event, now_ts),
            EventPhase::Draft
                | EventPhase::GraceReadOnly
                | EventPhase::Archived
                | EventPhase::Blocked
        ) {
            return Ok(TxOutcome::RegistrationClosed);
        }

        let Some(category) = Category::first_where(
            Category::id.eq(category_id) & Category::event_id.eq(event_id),
        )
        .await?
        else {
            return Ok(TxOutcome::NotFound);
        };

        if category.diarsipkan_pada.is_some() {
            return Ok(TxOutcome::RegistrationClosed);
        }
        if let Some(open_at) = category.buka_pada
            && now_ts < open_at
        {
            return Ok(TxOutcome::RegistrationClosed);
        }
        if let Some(close_at) = category.tutup_pada
            && now_ts > close_at
        {
            return Ok(TxOutcome::RegistrationClosed);
        }

        let waves = PriceWave::query()
            .filter(PriceWave::category_id.eq(category_id))
            .order_by(PriceWave::mulai_pada.asc())
            .get()
            .await?;

        let harga_live = if waves.is_empty() {
            category.harga
        } else {
            let Some(active_wave) = resolve_active_wave(&waves, now_ts) else {
                return Ok(TxOutcome::RegistrationClosed);
            };
            active_wave.harga
        };

        let updated = db::query!(
            tx,
            "UPDATE categories SET terisi = terisi + 1, updated_at = {now} WHERE id = {category_id} AND event_id = {event_id} AND diarsipkan_pada IS NULL AND terisi < kuota RETURNING id"
        )
        .select_one()
        .await?;

        let Some(_row) = updated else {
            // Re-check idempotency_key after waiting on the category row lock (handles last-seat replay)...
            if let Some(existing) = Registration::first_where(
                Registration::event_id.eq(event_id)
                    & Registration::idempotency_key.eq(&idempotency_key),
            )
            .await?
            {
                return Ok(check_existing(existing, category_id));
            }

            let exists = Category::first_where(
                Category::id.eq(category_id)
                    & Category::event_id.eq(event_id)
                    & Category::diarsipkan_pada.is_null(),
            )
            .await?
            .is_some();

            return Ok(if exists {
                TxOutcome::QuotaFull
            } else {
                TxOutcome::RegistrationClosed
            });
        };

        let inserted = db::query!(
            tx,
            "INSERT INTO registrations (event_id, category_id, idempotency_key, nama, email, status, harga_saat_daftar, kedaluwarsa_pada, created_at, updated_at) VALUES ({event_id}, {category_id}, {idempotency_key}, {nama}, {email}, 'menunggu_bayar', {harga_live}, {kedaluwarsa_pada}, {now}, {now}) ON CONFLICT (event_id, idempotency_key) DO NOTHING RETURNING id"
        )
        .select_one()
        .await?;

        // Concurrent duplicate won the unique constraint: abort tx so terisi rolls back cleanly...
        let Some(inserted_row) = inserted else {
            return Err(laravel::Error::msg(DUPLICATE_ROLLBACK_MARKER));
        };

        let reg_id: i64 = inserted_row.try_get("id")?;
        let registration = Registration::find_or_fail(reg_id as u64).await?;

        Ok(TxOutcome::Created(registration))
    })
    .await;

    match tx_result {
        Ok(TxOutcome::Created(registration)) => {
            crate::jobs::SendRegistrationConfirmation {
                registration_id: registration.id,
            }
            .dispatch()
            .await
            .map_err(|e| ReserveError::Database(e.to_string()))?;

            Ok(ReserveResult {
                registration,
                created: true,
            })
        }
        Ok(TxOutcome::Existing(registration)) => Ok(ReserveResult {
            registration,
            created: false,
        }),
        Ok(TxOutcome::NotFound) => Err(ReserveError::NotFound),
        Ok(TxOutcome::QuotaFull) => Err(ReserveError::QuotaFull),
        Ok(TxOutcome::RegistrationClosed) => Err(ReserveError::RegistrationClosed),
        Ok(TxOutcome::IdempotencyConflict) => Err(ReserveError::IdempotencyConflict),
        Err(err) if err.to_string().contains(DUPLICATE_ROLLBACK_MARKER) => {
            let existing = Registration::first_where(
                Registration::event_id.eq(event_id)
                    & Registration::idempotency_key.eq(&idempotency_key),
            )
            .await
            .map_err(|e| ReserveError::Database(e.to_string()))?
            .ok_or_else(|| ReserveError::Database("duplicate row disappeared".to_owned()))?;

            if existing.category_id != category_id {
                return Err(ReserveError::IdempotencyConflict);
            }

            Ok(ReserveResult {
                registration: existing,
                created: false,
            })
        }
        Err(err) => Err(ReserveError::Database(err.to_string())),
    }
}

enum FullTxOutcome {
    Created(u64),
    Existing(u64),
    QuotaFull,
    RegistrationClosed,
    IdempotencyConflict,
}

async fn cleanup_files(paths: &[String]) {
    for p in paths {
        let _ = storage::delete(p).await;
    }
}

pub async fn reserve_seat_full(
    input: FullRegistrationInput,
) -> Result<ReserveResult, FullRegisterError> {
    let mut errors = BTreeMap::new();
    let event_id = input.event_id;
    let category_id = input.category_id;
    let idempotency_key = input.idempotency_key.trim().to_owned();
    let nama = input.nama.trim().to_owned();
    let email = input.email.trim().to_ascii_lowercase();
    let whatsapp = input.whatsapp.trim().to_owned();
    let asal_instansi = input.asal_instansi.trim().to_owned();
    let nama_tim = input
        .nama_tim
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let nama_wali = input
        .nama_wali
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    if idempotency_key.is_empty() || idempotency_key.len() > 128 {
        errors.insert(
            "idempotency_key".to_owned(),
            "Kunci formulir tidak valid. Muat ulang halaman dan coba lagi.".to_owned(),
        );
    }
    if nama.is_empty() || nama.chars().count() > 120 {
        errors.insert(
            "nama".to_owned(),
            "Nama lengkap wajib diisi (maksimal 120 karakter).".to_owned(),
        );
    }
    if !is_valid_simple_email(&email) {
        errors.insert("email".to_owned(), "Format email tidak valid.".to_owned());
    }
    if !is_valid_whatsapp(&whatsapp) {
        errors.insert(
            "whatsapp".to_owned(),
            "Nomor WhatsApp wajib diisi (8 hingga 16 digit).".to_owned(),
        );
    }
    if asal_instansi.is_empty() || asal_instansi.chars().count() > 160 {
        errors.insert(
            "asal_instansi".to_owned(),
            "Asal instansi wajib diisi (maksimal 160 karakter).".to_owned(),
        );
    }
    if !input.persetujuan_data {
        errors.insert(
            "persetujuan_data".to_owned(),
            "Anda wajib menyetujui penggunaan data pribadi oleh panitia.".to_owned(),
        );
    }
    if input.di_bawah_umur {
        if !input.persetujuan_wali {
            errors.insert(
                "persetujuan_wali".to_owned(),
                "Peserta di bawah 18 tahun wajib menyertakan persetujuan orang tua/wali.".to_owned(),
            );
        }
        if nama_wali.is_none() || nama_wali.as_deref().is_some_and(|n| n.chars().count() > 120) {
            errors.insert(
                "nama_wali".to_owned(),
                "Nama orang tua/wali wajib diisi (maksimal 120 karakter).".to_owned(),
            );
        }
    }

    let event = Event::find(event_id)
        .await
        .map_err(|e| FullRegisterError::Database(e.to_string()))?
        .ok_or(FullRegisterError::NotFound)?;
    let now = laravel::now();
    let now_ts = now.timestamp();
    if matches!(
        compute_event_phase(&event, now_ts),
        EventPhase::Draft
            | EventPhase::GraceReadOnly
            | EventPhase::Archived
            | EventPhase::Blocked
    ) {
        return Err(FullRegisterError::RegistrationClosed);
    }

    let category = Category::first_where(
        Category::id.eq(category_id) & Category::event_id.eq(event_id),
    )
    .await
    .map_err(|e| FullRegisterError::Database(e.to_string()))?
    .ok_or(FullRegisterError::NotFound)?;

    if category.diarsipkan_pada.is_some()
        || category.buka_pada.is_some_and(|t| now_ts < t)
        || category.tutup_pada.is_some_and(|t| now_ts > t)
    {
        return Err(FullRegisterError::RegistrationClosed);
    }

    // Validate team fields and member uniqueness (case-insensitive).
    let mut clean_members: Vec<TeamMemberInput> = Vec::new();
    if category.jenis == "tim" {
        if nama_tim.is_none() || nama_tim.as_deref().is_some_and(|n| n.chars().count() > 120) {
            errors.insert(
                "nama_tim".to_owned(),
                "Nama tim wajib diisi (maksimal 120 karakter).".to_owned(),
            );
        }
        let mut seen_emails = BTreeSet::new();
        seen_emails.insert(email.clone());
        for (idx, member) in input.members.iter().enumerate() {
            let m_nama = member.nama.trim().to_owned();
            let m_email = member.email.trim().to_ascii_lowercase();
            let m_wa = member.whatsapp.trim().to_owned();
            let slot = idx + 2;
            if m_nama.is_empty() && m_email.is_empty() && m_wa.is_empty() {
                continue;
            }
            if m_nama.is_empty() || m_nama.chars().count() > 120 {
                errors.insert(
                    format!("members.{idx}.nama"),
                    format!("Nama anggota {slot} wajib diisi (maksimal 120 karakter)."),
                );
            }
            if !is_valid_simple_email(&m_email) {
                errors.insert(
                    format!("members.{idx}.email"),
                    format!("Email anggota {slot} tidak valid."),
                );
            } else if !seen_emails.insert(m_email.clone()) {
                errors.insert(
                    format!("members.{idx}.email"),
                    format!("Email anggota {slot} tidak boleh sama dengan anggota lain."),
                );
            }
            if !is_valid_whatsapp(&m_wa) {
                errors.insert(
                    format!("members.{idx}.whatsapp"),
                    format!("Nomor WhatsApp anggota {slot} wajib diisi (8 hingga 16 digit)."),
                );
            }
            clean_members.push(TeamMemberInput {
                nama: m_nama,
                email: m_email,
                whatsapp: m_wa,
            });
        }
        let total_people = 1 + clean_members.len() as i32;
        if total_people < category.anggota_min || total_people > category.anggota_maks {
            errors.insert(
                "members".to_owned(),
                format!(
                    "Jumlah anggota tim (termasuk ketua) harus antara {} hingga {} orang.",
                    category.anggota_min, category.anggota_maks
                ),
            );
        }
    }

    // Load strictly active custom fields (excludes archived and is_system rows).
    let custom_fields = FormField::query()
        .filter(
            FormField::event_id.eq(event_id)
                & FormField::diarsipkan_pada.is_null()
                & FormField::is_system.eq(false),
        )
        .order_by(FormField::urutan.asc())
        .order_by(FormField::id.asc())
        .get()
        .await
        .map_err(|e| FullRegisterError::Database(e.to_string()))?;

    struct PreparedAnswer {
        form_field_id: u64,
        nilai_teks: Option<String>,
        nilai_json: Option<String>,
        file_upload: Option<(String, String, String, Vec<u8>)>, // (orig_name, mime, ext, bytes)
    }

    let mut prepared_answers: Vec<PreparedAnswer> = Vec::new();
    for field in &custom_fields {
        let key = format!("answers.{}", field.id);
        match field.jenis.as_str() {
            "pilihan_ganda" => {
                let allowed: BTreeSet<String> = field
                    .opsi_json
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(|s| s.trim().to_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                let mut seen = BTreeSet::new();
                let mut selected = Vec::new();
                let mut has_invalid = false;
                if let Some(vals) = input.answers_multi.get(&field.id) {
                    for raw_val in vals {
                        let trimmed = raw_val.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if !allowed.is_empty() && !allowed.contains(trimmed) {
                            has_invalid = true;
                            continue;
                        }
                        if seen.insert(trimmed.to_owned()) {
                            selected.push(trimmed.to_owned());
                        }
                    }
                }
                if has_invalid {
                    errors.insert(key, format!("Pilihan untuk {} tidak valid.", field.label));
                } else if field.wajib && selected.is_empty() {
                    errors.insert(key, format!("{} wajib dipilih minimal satu.", field.label));
                } else if !selected.is_empty() {
                    let json_str =
                        serde_json::to_string(&selected).unwrap_or_else(|_| "[]".to_owned());
                    prepared_answers.push(PreparedAnswer {
                        form_field_id: field.id,
                        nilai_teks: None,
                        nilai_json: Some(json_str),
                        file_upload: None,
                    });
                }
            }
            "unggah_berkas" => {
                if let Some(up) = input.answers_files.get(&field.id) {
                    if up.bytes.is_empty() || up.bytes.len() > MAX_PROOF_BYTES {
                        errors.insert(
                            key,
                            format!("{}: ukuran berkas harus antara 1 byte hingga 5 MB.", field.label),
                        );
                    } else if let Some((mime, ext)) = sniff_allowed_mime(&up.bytes) {
                        prepared_answers.push(PreparedAnswer {
                            form_field_id: field.id,
                            nilai_teks: None,
                            nilai_json: None,
                            file_upload: Some((
                                sanitize_original_filename(&up.original_name),
                                mime.to_owned(),
                                ext.to_owned(),
                                up.bytes.clone(),
                            )),
                        });
                    } else {
                        errors.insert(
                            key,
                            format!(
                                "{}: format berkas tidak didukung. Gunakan PDF, PNG, JPG, atau WebP.",
                                field.label
                            ),
                        );
                    }
                } else if field.wajib {
                    errors.insert(key, format!("{} wajib diunggah.", field.label));
                }
            }
            other => {
                let raw = input
                    .answers_text
                    .get(&field.id)
                    .map(|s| s.trim().to_owned())
                    .unwrap_or_default();
                if field.wajib && raw.is_empty() {
                    errors.insert(key, format!("{} wajib diisi.", field.label));
                    continue;
                }
                if raw.is_empty() {
                    continue;
                }
                if raw.chars().count() > 2000 {
                    errors.insert(key, format!("{} maksimal 2000 karakter.", field.label));
                    continue;
                }
                match other {
                    "angka" if !raw.parse::<f64>().is_ok_and(f64::is_finite) => {
                        errors.insert(key, format!("{} harus berupa angka yang valid.", field.label));
                        continue;
                    }
                    "tanggal" if raw.parse::<laravel::time::civil::Date>().is_err() => {
                        errors.insert(key, format!("{} harus berupa tanggal yang valid (YYYY-MM-DD).", field.label));
                        continue;
                    }
                    "whatsapp" if !is_valid_whatsapp(&raw) => {
                        errors.insert(
                            key,
                            format!("{} harus berupa nomor WhatsApp yang valid.", field.label),
                        );
                        continue;
                    }
                    "pilihan_tunggal" => {
                        let allowed: BTreeSet<String> = field
                            .opsi_json
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(Value::as_str)
                                    .map(|s| s.trim().to_owned())
                                    .collect()
                            })
                            .unwrap_or_default();
                        if !allowed.is_empty() && !allowed.contains(&raw) {
                            errors.insert(key, format!("Pilihan untuk {} tidak valid.", field.label));
                            continue;
                        }
                    }
                    _ => {}
                }
                prepared_answers.push(PreparedAnswer {
                    form_field_id: field.id,
                    nilai_teks: Some(raw),
                    nilai_json: None,
                    file_upload: None,
                });
            }
        }
    }

    if !errors.is_empty() {
        return Err(FullRegisterError::Validation(errors));
    }

    // Store requirement files privately before starting the DB transaction, tracking all written paths for cleanup.
    let mut written_paths: Vec<String> = Vec::new();
    struct ReadyAnswer {
        form_field_id: i64,
        nilai_teks: Option<String>,
        nilai_json: Option<String>,
        berkas_path: Option<String>,
        berkas_nama_asli: Option<String>,
        berkas_mime: Option<String>,
        berkas_ukuran: Option<i64>,
    }
    let mut ready_answers: Vec<ReadyAnswer> = Vec::with_capacity(prepared_answers.len());
    for pa in prepared_answers {
        if let Some((orig_name, mime, ext, bytes)) = pa.file_upload {
            let file_id = laravel::str::uuid().simple().to_string();
            let path = format!("reg-files/event-{event_id}/{file_id}.{ext}");
            if let Err(err) = storage::put(&path, &bytes).await {
                cleanup_files(&written_paths).await;
                return Err(FullRegisterError::Database(err.to_string()));
            }
            written_paths.push(path.clone());
            ready_answers.push(ReadyAnswer {
                form_field_id: pa.form_field_id as i64,
                nilai_teks: None,
                nilai_json: None,
                berkas_path: Some(path),
                berkas_nama_asli: Some(orig_name),
                berkas_mime: Some(mime),
                berkas_ukuran: Some(bytes.len() as i64),
            });
        } else {
            ready_answers.push(ReadyAnswer {
                form_field_id: pa.form_field_id as i64,
                nilai_teks: pa.nilai_teks,
                nilai_json: pa.nilai_json,
                berkas_path: None,
                berkas_nama_asli: None,
                berkas_mime: None,
                berkas_ukuran: None,
            });
        }
    }

    let kedaluwarsa_pada = now.clone() + input.ttl_minutes.minutes();
    let eid = event_id as i64;
    let cid = category_id as i64;
    let org_id = event.organization_id;
    let subdomain = event.subdomain.clone();
    let year = current_wib_year(now_ts);
    let cat_jenis = category.jenis.clone();
    let cat_harga = category.harga;
    let persetujuan_data = input.persetujuan_data;
    let di_bawah_umur = input.di_bawah_umur;
    let persetujuan_wali = input.persetujuan_wali;
    let mode_akses_peserta = event.mode_akses_peserta.clone();
    let auth_participant_id = input.authenticated_participant_id;

    let tx_result: laravel::Result<FullTxOutcome> = db::transaction(async |tx| {
        if let Some(existing) = db::query!(
            tx,
            "SELECT id, category_id FROM registrations WHERE event_id = {eid} AND idempotency_key = {idempotency_key} LIMIT 1"
        )
        .select_one()
        .await?
        {
            let ex_id: i64 = existing.try_get("id")?;
            let ex_cid: i64 = existing.try_get("category_id")?;
            return Ok(if ex_cid == cid {
                FullTxOutcome::Existing(ex_id as u64)
            } else {
                FullTxOutcome::IdempotencyConflict
            });
        }

        let wave_rows = db::query!(
            tx,
            "SELECT id, category_id, nama, harga, mulai_pada, berakhir_pada, created_at, updated_at FROM price_waves WHERE category_id = {cid} ORDER BY mulai_pada ASC"
        )
        .select()
        .await?;
        let harga_live = if wave_rows.is_empty() {
            cat_harga
        } else {
            let mut active_price = None;
            for wr in &wave_rows {
                let start: Timestamp = wr.try_get("mulai_pada")?;
                let end: Timestamp = wr.try_get("berakhir_pada")?;
                if now_ts >= start && now_ts <= end {
                    let h: i32 = wr.try_get("harga")?;
                    active_price = Some(h);
                    break;
                }
            }
            let Some(p) = active_price else {
                return Ok(FullTxOutcome::RegistrationClosed);
            };
            p
        };

        let updated = db::query!(
            tx,
            "UPDATE categories SET terisi = terisi + 1, updated_at = {now} WHERE id = {cid} AND event_id = {eid} AND diarsipkan_pada IS NULL AND terisi < kuota RETURNING id"
        )
        .select_one()
        .await?;
        let Some(_row) = updated else {
            if let Some(existing) = db::query!(
                tx,
                "SELECT id, category_id FROM registrations WHERE event_id = {eid} AND idempotency_key = {idempotency_key} LIMIT 1"
            )
            .select_one()
            .await?
            {
                let ex_id: i64 = existing.try_get("id")?;
                let ex_cid: i64 = existing.try_get("category_id")?;
                return Ok(if ex_cid == cid {
                    FullTxOutcome::Existing(ex_id as u64)
                } else {
                    FullTxOutcome::IdempotencyConflict
                });
            }
            let exists = db::query!(
                tx,
                "SELECT id FROM categories WHERE id = {cid} AND event_id = {eid} AND diarsipkan_pada IS NULL LIMIT 1"
            )
            .select_one()
            .await?
            .is_some();
            return Ok(if exists {
                FullTxOutcome::QuotaFull
            } else {
                FullTxOutcome::RegistrationClosed
            });
        };

        // Link participant row cleanly while preventing anonymous attachment to password-protected accounts.
        let participant_id: Option<i64> = if let Some(auth_pid) = auth_participant_id {
            let apid = auth_pid as i64;
            let owned = db::query!(
                tx,
                "SELECT id FROM participants WHERE id = {apid} AND event_id = {eid} LIMIT 1"
            )
            .select_one()
            .await?;
            owned.map(|r| r.try_get::<i64>("id")).transpose()?
        } else {
            let existing_pt = db::query!(
                tx,
                "SELECT id, password_hash FROM participants WHERE event_id = {eid} AND email = {email} LIMIT 1"
            )
            .select_one()
            .await?;
            match existing_pt {
                Some(row) => {
                    let pw: Option<String> = row.try_get("password_hash")?;
                    if mode_akses_peserta == "dengan_akun" && pw.is_some() {
                        None
                    } else {
                        Some(row.try_get::<i64>("id")?)
                    }
                }
                None => {
                    db::query!(
                        tx,
                        "INSERT INTO participants (event_id, email, nama, whatsapp, asal_instansi, created_at, updated_at) VALUES ({eid}, {email}, {nama}, {whatsapp}, {asal_instansi}, {now}, {now}) ON CONFLICT (event_id, email) DO NOTHING"
                    )
                    .statement()
                    .await?;
                    let p_row = db::query!(
                        tx,
                        "SELECT id, password_hash FROM participants WHERE event_id = {eid} AND email = {email} LIMIT 1"
                    )
                    .select_one()
                    .await?
                    .ok_or_else(|| laravel::Error::msg("participant lookup returned no row"))?;
                    let pw: Option<String> = p_row.try_get("password_hash")?;
                    if mode_akses_peserta == "dengan_akun" && pw.is_some() {
                        None
                    } else {
                        Some(p_row.try_get::<i64>("id")?)
                    }
                }
            }
        };

        let status_val = if harga_live == 0 {
            "lunas"
        } else {
            "menunggu_bayar"
        };
        let kode_unik = if harga_live == 0 {
            0
        } else {
            generate_kode_unik()
        };
        let status_token = generate_status_token();

        let mut reg_id_opt: Option<i64> = None;
        let mut nomor_pendaftaran = String::new();
        for attempt in 0..5 {
            nomor_pendaftaran = generate_registration_number(&subdomain, year);
            db::query!(tx, "SAVEPOINT reg_nomor_sp")
                .statement()
                .await?;
            let ins_res = db::query!(
                tx,
                "INSERT INTO registrations (event_id, category_id, participant_id, idempotency_key, nomor_pendaftaran, status_token, nama, email, whatsapp, asal_instansi, status, harga_saat_daftar, kode_unik, persetujuan_data, di_bawah_umur, persetujuan_wali, nama_wali, kedaluwarsa_pada, created_at, updated_at) VALUES ({eid}, {cid}, {participant_id}, {idempotency_key}, {nomor_pendaftaran}, {status_token}, {nama}, {email}, {whatsapp}, {asal_instansi}, {status_val}, {harga_live}, {kode_unik}, {persetujuan_data}, {di_bawah_umur}, {persetujuan_wali}, {nama_wali}, {kedaluwarsa_pada}, {now}, {now}) ON CONFLICT (event_id, idempotency_key) DO NOTHING RETURNING id"
            )
            .select_one()
            .await;

            match ins_res {
                Ok(Some(inserted_row)) => {
                    db::query!(tx, "RELEASE SAVEPOINT reg_nomor_sp")
                        .statement()
                        .await?;
                    reg_id_opt = Some(inserted_row.try_get("id")?);
                    break;
                }
                Ok(None) => {
                    db::query!(tx, "RELEASE SAVEPOINT reg_nomor_sp")
                        .statement()
                        .await?;
                    return Err(laravel::Error::msg(DUPLICATE_ROLLBACK_MARKER));
                }
                Err(err)
                    if err.to_string().contains("registrations_event_nomor_uidx")
                        && attempt < 4 =>
                {
                    db::query!(tx, "ROLLBACK TO SAVEPOINT reg_nomor_sp")
                        .statement()
                        .await?;
                    db::query!(tx, "RELEASE SAVEPOINT reg_nomor_sp")
                        .statement()
                        .await?;
                    continue;
                }
                Err(err) => {
                    let _ = db::query!(tx, "ROLLBACK TO SAVEPOINT reg_nomor_sp")
                        .statement()
                        .await;
                    return Err(err);
                }
            }
        }
        let reg_id = reg_id_opt
            .ok_or_else(|| laravel::Error::msg("failed to generate unique nomor_pendaftaran"))?;

        if cat_jenis == "tim" {
            let t_name = nama_tim.as_deref().unwrap_or(&nama);
            let team_row = db::query!(
                tx,
                "INSERT INTO teams (registration_id, event_id, nama_tim, asal_instansi, created_at, updated_at) VALUES ({reg_id}, {eid}, {t_name}, {asal_instansi}, {now}, {now}) RETURNING id"
            )
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg("team insert returned no id"))?;
            let team_id: i64 = team_row.try_get("id")?;

            db::query!(
                tx,
                "INSERT INTO team_members (team_id, nama, email, whatsapp, peran, urutan, created_at, updated_at) VALUES ({team_id}, {nama}, {email}, {whatsapp}, 'ketua', 0, {now}, {now})"
            )
            .statement()
            .await?;

            for (idx, m) in clean_members.iter().enumerate() {
                let urutan = (idx + 1) as i32;
                let mn = &m.nama;
                let me = &m.email;
                let mw = &m.whatsapp;
                db::query!(
                    tx,
                    "INSERT INTO team_members (team_id, nama, email, whatsapp, peran, urutan, created_at, updated_at) VALUES ({team_id}, {mn}, {me}, {mw}, 'anggota', {urutan}, {now}, {now})"
                )
                .statement()
                .await?;
            }
        }

        for ans in &ready_answers {
            let fid = ans.form_field_id;
            let nt = ans.nilai_teks.as_deref();
            let nj = ans.nilai_json.as_deref();
            let bp = ans.berkas_path.as_deref();
            let bn = ans.berkas_nama_asli.as_deref();
            let bm = ans.berkas_mime.as_deref();
            let bu = ans.berkas_ukuran;
            db::query!(
                tx,
                "INSERT INTO registration_answers (registration_id, form_field_id, nilai_teks, nilai_json, berkas_path, berkas_nama_asli, berkas_mime, berkas_ukuran, created_at, updated_at) VALUES ({reg_id}, {fid}, {nt}, {nj}::jsonb, {bp}, {bn}, {bm}, {bu}, {now}, {now})"
            )
            .statement()
            .await?;
        }

        if harga_live == 0 {
            db::query!(
                tx,
                "INSERT INTO payments (registration_id, berkas_bukti, mime_type, metode, jumlah, status, diperiksa_pada, created_at, updated_at) VALUES ({reg_id}, '', '', 'gratis', 0, 'disetujui', {now}, {now}, {now})"
            )
            .statement()
            .await?;
        }

        record_activity_tx(
            tx,
            Some(org_id),
            None,
            "registration.created",
            "registration",
            Some(reg_id as u64),
            "Pendaftaran baru tercatat dari portal",
            json!({
                "nomor_pendaftaran": nomor_pendaftaran,
                "category_id": category_id,
                "status": status_val,
            }),
        )
        .await?;

        Ok(FullTxOutcome::Created(reg_id as u64))
    })
    .await;

    match tx_result {
        Ok(FullTxOutcome::Created(reg_id)) => {
            let registration = Registration::find_or_fail(reg_id)
                .await
                .map_err(|e| FullRegisterError::Database(e.to_string()))?;
            if let Err(err) = (crate::jobs::SendRegistrationConfirmation {
                registration_id: registration.id,
            })
            .dispatch()
            .await
            {
                tracing::warn!(
                    registration_id = registration.id,
                    error = %err,
                    "failed to dispatch registration confirmation email"
                );
            }
            Ok(ReserveResult {
                registration,
                created: true,
            })
        }
        Ok(FullTxOutcome::Existing(reg_id)) => {
            cleanup_files(&written_paths).await;
            let registration = Registration::find_or_fail(reg_id)
                .await
                .map_err(|e| FullRegisterError::Database(e.to_string()))?;
            Ok(ReserveResult {
                registration,
                created: false,
            })
        }
        Ok(FullTxOutcome::QuotaFull) => {
            cleanup_files(&written_paths).await;
            Err(FullRegisterError::QuotaFull)
        }
        Ok(FullTxOutcome::RegistrationClosed) => {
            cleanup_files(&written_paths).await;
            Err(FullRegisterError::RegistrationClosed)
        }
        Ok(FullTxOutcome::IdempotencyConflict) => {
            cleanup_files(&written_paths).await;
            Err(FullRegisterError::IdempotencyConflict)
        }
        Err(err) if err.to_string().contains(DUPLICATE_ROLLBACK_MARKER) => {
            cleanup_files(&written_paths).await;
            let existing = Registration::first_where(
                Registration::event_id.eq(event_id)
                    & Registration::idempotency_key.eq(&idempotency_key),
            )
            .await
            .map_err(|e| FullRegisterError::Database(e.to_string()))?
            .ok_or_else(|| FullRegisterError::Database("duplicate row disappeared".to_owned()))?;
            if existing.category_id != category_id {
                return Err(FullRegisterError::IdempotencyConflict);
            }
            Ok(ReserveResult {
                registration: existing,
                created: false,
            })
        }
        Err(err) => {
            cleanup_files(&written_paths).await;
            Err(FullRegisterError::Database(err.to_string()))
        }
    }
}
