use laravel::db;
use serde_json::Value;

use crate::actions::events::{EventActionError, ensure_editable, load_org_event};
use crate::models::FormField;

pub const MAX_ACTIVE_FILE_UPLOAD_FIELDS: i64 = 3;

pub const ALLOWED_FIELD_TYPES: [&str; 8] = [
    "teks_pendek",
    "teks_panjang",
    "angka",
    "pilihan_tunggal",
    "pilihan_ganda",
    "tanggal",
    "whatsapp",
    "unggah_berkas",
];

const SENSITIVE_TERMS: &[&str] = &[
    "password",
    "kata sandi",
    "sandi",
    "pin",
    "otp",
    "cvv",
    "cvc",
    "nomor kartu",
    "kartu kredit",
    "kode rahasia",
    "passcode",
];

pub fn is_sensitive_label(label: &str) -> bool {
    let normalized: String = label
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect();
    let padded = format!(" {} ", normalized.split_whitespace().collect::<Vec<_>>().join(" "));

    SENSITIVE_TERMS
        .iter()
        .any(|term| padded.contains(&format!(" {term} ")))
}

#[derive(Debug)]
pub enum FormFieldError {
    NotFound,
    Validation(&'static str, String),
    Database(String),
}

#[derive(Debug, Clone)]
pub struct FormFieldInput {
    pub label: String,
    pub jenis: String,
    pub wajib: bool,
    pub opsi_json: Value,
}

fn map_event_err(err: EventActionError) -> FormFieldError {
    match err {
        EventActionError::NotFound => FormFieldError::NotFound,
        EventActionError::Validation(f, m) => FormFieldError::Validation(f, m),
        EventActionError::Conflict(m) => FormFieldError::Validation("status", m),
        EventActionError::Forbidden(m) => FormFieldError::Validation("status", m.to_owned()),
        EventActionError::Database(m) => FormFieldError::Database(m),
    }
}

fn validate_field_input(input: &FormFieldInput) -> Result<(String, String, String), FormFieldError> {
    let label = input.label.trim().to_owned();
    if label.is_empty() || label.chars().count() > 120 {
        return Err(FormFieldError::Validation(
            "label",
            "Label isian wajib diisi (maksimal 120 karakter).".to_owned(),
        ));
    }
    if is_sensitive_label(&label) {
        return Err(FormFieldError::Validation(
            "label",
            "Form pendaftaran tidak boleh meminta kata sandi, PIN, OTP, CVV, atau nomor kartu.".to_owned(),
        ));
    }
    let jenis = input.jenis.trim().to_ascii_lowercase();
    if !ALLOWED_FIELD_TYPES.contains(&jenis.as_str()) {
        return Err(FormFieldError::Validation(
            "jenis",
            "Jenis isian tidak didukung.".to_owned(),
        ));
    }
    let opsi_clean: Vec<String> = input
        .opsi_json
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().chars().take(100).collect::<String>())
                .filter(|s| !s.is_empty())
                .take(30)
                .collect()
        })
        .unwrap_or_default();
    if matches!(jenis.as_str(), "pilihan_tunggal" | "pilihan_ganda") && opsi_clean.is_empty() {
        return Err(FormFieldError::Validation(
            "opsi_json",
            "Tambahkan minimal satu opsi untuk pilihan tunggal atau ganda.".to_owned(),
        ));
    }
    let opsi_str = serde_json::to_string(&opsi_clean).unwrap_or_else(|_| "[]".to_owned());
    Ok((label, jenis, opsi_str))
}

async fn ensure_file_upload_cap_tx(
    tx: &mut db::Transaction<'_>,
    event_id: u64,
    exclude_field_id: Option<u64>,
) -> Result<(), FormFieldError> {
    let eid = event_id as i64;
    // Serialize concurrent unggah_berkas creates/updates against the parent event row.
    db::query!(tx, "SELECT id FROM events WHERE id = {eid} FOR UPDATE")
        .select_one()
        .await
        .map_err(|e| FormFieldError::Database(e.to_string()))?;

    let row = match exclude_field_id {
        Some(fid) => {
            let excl = fid as i64;
            db::query!(
                tx,
                "SELECT COUNT(*) AS cnt FROM form_fields WHERE event_id = {eid} AND jenis = 'unggah_berkas' AND diarsipkan_pada IS NULL AND id <> {excl}"
            )
            .select_one()
            .await
        }
        None => {
            db::query!(
                tx,
                "SELECT COUNT(*) AS cnt FROM form_fields WHERE event_id = {eid} AND jenis = 'unggah_berkas' AND diarsipkan_pada IS NULL"
            )
            .select_one()
            .await
        }
    }
    .map_err(|e| FormFieldError::Database(e.to_string()))?;

    let count = row
        .and_then(|r| r.try_get::<i64>("cnt").ok())
        .unwrap_or(0);
    if count >= MAX_ACTIVE_FILE_UPLOAD_FIELDS {
        return Err(FormFieldError::Validation(
            "jenis",
            "Maksimal 3 isian unggah berkas aktif per event.".to_owned(),
        ));
    }
    Ok(())
}

pub async fn create_form_field(
    org_id: u64,
    event_id: u64,
    input: FormFieldInput,
) -> Result<FormField, FormFieldError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;
    let (label, jenis, opsi_str) = validate_field_input(&input)?;

    let eid = event_id as i64;
    let wajib = input.wajib;
    let now = laravel::now();

    let fid_res: laravel::Result<Result<i64, FormFieldError>> = db::transaction(async |tx| {
        if jenis == "unggah_berkas" {
            if let Err(err) = ensure_file_upload_cap_tx(tx, event_id, None).await {
                return Ok(Err(err));
            }
        }
        let max_row = db::query!(
            tx,
            "SELECT COALESCE(MAX(urutan), -1) AS max_u FROM form_fields WHERE event_id = {eid}"
        )
        .select_one()
        .await?;
        let next_urutan = max_row
            .and_then(|r| r.try_get::<i32>("max_u").ok())
            .unwrap_or(-1)
            + 1;

        let row = db::query!(
            tx,
            "INSERT INTO form_fields (event_id, label, jenis, wajib, opsi_json, urutan, is_system, created_at, updated_at) VALUES ({eid}, {label}, {jenis}, {wajib}, {opsi_str}::jsonb, {next_urutan}, FALSE, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("form field insert returned no id"))?;
        let fid: i64 = row.try_get("id")?;
        Ok(Ok(fid))
    })
    .await;

    let fid = match fid_res {
        Ok(Ok(id)) => id,
        Ok(Err(err)) => return Err(err),
        Err(err) => return Err(FormFieldError::Database(err.to_string())),
    };

    FormField::find(fid as u64)
        .await
        .map_err(|e| FormFieldError::Database(e.to_string()))?
        .ok_or(FormFieldError::NotFound)
}

pub async fn update_form_field(
    org_id: u64,
    event_id: u64,
    field_id: u64,
    input: FormFieldInput,
) -> Result<FormField, FormFieldError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let existing = FormField::first_where(
        FormField::id.eq(field_id) & FormField::event_id.eq(event_id),
    )
    .await
    .map_err(|e| FormFieldError::Database(e.to_string()))?
    .ok_or(FormFieldError::NotFound)?;

    if existing.is_system {
        return Err(FormFieldError::Validation(
            "label",
            "Isian bawaan sistem tidak dapat diubah.".to_owned(),
        ));
    }

    let (label, jenis, opsi_str) = validate_field_input(&input)?;
    let fid = field_id as i64;
    let eid = event_id as i64;
    let wajib = input.wajib;
    let now = laravel::now();
    let check_cap = jenis == "unggah_berkas" && existing.diarsipkan_pada.is_none();

    let upd_res: laravel::Result<Result<(), FormFieldError>> = db::transaction(async |tx| {
        if check_cap {
            if let Err(err) = ensure_file_upload_cap_tx(tx, event_id, Some(field_id)).await {
                return Ok(Err(err));
            }
        }
        db::query!(
            tx,
            "UPDATE form_fields SET label = {label}, jenis = {jenis}, wajib = {wajib}, opsi_json = {opsi_str}::jsonb, updated_at = {now} WHERE id = {fid} AND event_id = {eid}"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await;

    match upd_res {
        Ok(Ok(())) => {}
        Ok(Err(err)) => return Err(err),
        Err(err) => return Err(FormFieldError::Database(err.to_string())),
    }

    FormField::find(field_id)
        .await
        .map_err(|e| FormFieldError::Database(e.to_string()))?
        .ok_or(FormFieldError::NotFound)
}

pub async fn move_form_field(
    org_id: u64,
    event_id: u64,
    field_id: u64,
    direction: &str,
) -> Result<(), FormFieldError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let mut fields = FormField::query()
        .filter(FormField::event_id.eq(event_id) & FormField::diarsipkan_pada.is_null())
        .order_by(FormField::urutan.asc())
        .order_by(FormField::id.asc())
        .get()
        .await
        .map_err(|e| FormFieldError::Database(e.to_string()))?;

    let Some(idx) = fields.iter().position(|f| f.id == field_id) else {
        return Err(FormFieldError::NotFound);
    };
    let swap_idx = match direction {
        "up" if idx > 0 => idx - 1,
        "down" if idx + 1 < fields.len() => idx + 1,
        _ => return Ok(()),
    };
    fields.swap(idx, swap_idx);

    let now = laravel::now();
    let eid = event_id as i64;
    db::transaction(async |tx| {
        for (pos, field) in fields.iter().enumerate() {
            let fid = field.id as i64;
            let urutan = pos as i32;
            db::query!(
                tx,
                "UPDATE form_fields SET urutan = {urutan}, updated_at = {now} WHERE id = {fid} AND event_id = {eid}"
            )
            .update()
            .await?;
        }
        Ok::<(), laravel::Error>(())
    })
    .await
    .map_err(|e| FormFieldError::Database(e.to_string()))?;

    Ok(())
}

pub async fn archive_form_field(
    org_id: u64,
    event_id: u64,
    field_id: u64,
) -> Result<(), FormFieldError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let existing = FormField::first_where(
        FormField::id.eq(field_id) & FormField::event_id.eq(event_id),
    )
    .await
    .map_err(|e| FormFieldError::Database(e.to_string()))?
    .ok_or(FormFieldError::NotFound)?;

    if existing.is_system {
        return Err(FormFieldError::Validation(
            "is_system",
            "Isian bawaan sistem tidak dapat diarsipkan.".to_owned(),
        ));
    }

    let fid = field_id as i64;
    let eid = event_id as i64;
    let now = laravel::now();
    db::query!(
        "UPDATE form_fields SET diarsipkan_pada = {now}, updated_at = {now} WHERE id = {fid} AND event_id = {eid}"
    )
    .update()
    .await
    .map_err(|e| FormFieldError::Database(e.to_string()))?;

    Ok(())
}
