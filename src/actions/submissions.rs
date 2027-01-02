use laravel::db;
use laravel::storage;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::actions::events::{EventPhase, compute_event_phase};
use crate::models::{Event, Submission};

pub const MAX_SUBMISSION_BYTES: usize = 10 * 1024 * 1024;

pub fn sniff_submission_mime(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else if bytes.len() >= 4
        && (bytes.starts_with(&[b'P', b'K', 0x03, 0x04])
            || bytes.starts_with(&[b'P', b'K', 0x05, 0x06]))
    {
        Some(("application/zip", "zip"))
    } else {
        None
    }
}

pub fn validate_external_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return false;
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return false;
    }
    let rest = if lower.starts_with("https://") {
        &trimmed[8..]
    } else {
        &trimmed[7..]
    };
    !rest.is_empty() && !rest.starts_with('/')
}

fn sanitize_original_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("karya");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .take(160)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "karya".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[derive(Debug)]
pub enum SubmissionError {
    NotFound,
    Forbidden(String),
    Conflict(String),
    Validation(&'static str, String),
    Database(String),
}

#[derive(Debug, Clone)]
pub struct SubmissionFileUpload {
    pub original_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct UpsertSubmissionInput {
    pub event_id: u64,
    pub participant_id: u64,
    pub registration_id: u64,
    pub judul: String,
    pub deskripsi: Option<String>,
    pub tautan_eksternal: Option<String>,
    pub file: Option<SubmissionFileUpload>,
}

pub async fn upsert_submission_for_participant(
    input: UpsertSubmissionInput,
) -> Result<Submission, SubmissionError> {
    let judul = input.judul.trim().to_owned();
    if judul.is_empty() || judul.chars().count() > 200 {
        return Err(SubmissionError::Validation(
            "judul",
            "Judul karya wajib diisi (maksimal 200 karakter).".to_owned(),
        ));
    }

    let deskripsi = input
        .deskripsi
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if deskripsi.as_deref().is_some_and(|d| d.chars().count() > 2000) {
        return Err(SubmissionError::Validation(
            "deskripsi",
            "Deskripsi karya maksimal 2000 karakter.".to_owned(),
        ));
    }

    let tautan_eksternal = input
        .tautan_eksternal
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(ref url) = tautan_eksternal
        && !validate_external_url(url)
    {
        return Err(SubmissionError::Validation(
            "tautan_eksternal",
            "Tautan karya harus berupa URL http:// atau https:// yang valid tanpa spasi.".to_owned(),
        ));
    }

    let event = Event::find(input.event_id)
        .await
        .map_err(|e| SubmissionError::Database(e.to_string()))?
        .ok_or(SubmissionError::NotFound)?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(SubmissionError::NotFound);
    }
    let now = laravel::now();
    let now_ts = now.timestamp();
    let phase = compute_event_phase(&event, now_ts);
    if matches!(phase, EventPhase::Draft | EventPhase::Blocked) {
        return Err(SubmissionError::NotFound);
    }
    if phase == EventPhase::Archived {
        return Err(SubmissionError::Conflict(
            "Event telah selesai dan tidak lagi menerima karya.".to_owned(),
        ));
    }

    let prepared_file = if let Some(up) = input.file {
        if up.bytes.is_empty() || up.bytes.len() > MAX_SUBMISSION_BYTES {
            return Err(SubmissionError::Validation(
                "berkas",
                "Ukuran berkas karya harus antara 1 byte hingga 10 MB.".to_owned(),
            ));
        }
        let Some((mime, ext)) = sniff_submission_mime(&up.bytes) else {
            return Err(SubmissionError::Validation(
                "berkas",
                "Format berkas karya tidak didukung. Gunakan PDF, ZIP, PNG, JPG, atau WebP."
                    .to_owned(),
            ));
        };
        Some((
            sanitize_original_filename(&up.original_name),
            mime.to_owned(),
            ext.to_owned(),
            up.bytes,
        ))
    } else {
        None
    };

    let existing_sub = Submission::first_where(
        Submission::registration_id.eq(input.registration_id)
            & Submission::event_id.eq(input.event_id),
    )
    .await
    .map_err(|e| SubmissionError::Database(e.to_string()))?;

    let will_have_file = prepared_file.is_some()
        || existing_sub
            .as_ref()
            .and_then(|s| s.berkas_path.as_deref())
            .is_some_and(|p| !p.is_empty());
    if tautan_eksternal.is_none() && !will_have_file {
        return Err(SubmissionError::Validation(
            "berkas",
            "Isi tautan karya atau unggah berkas karya terlebih dahulu.".to_owned(),
        ));
    }

    // Store new file privately before the DB transaction; delete it if the tx rejects/fails.
    let mut new_file_meta: Option<(String, String, String, i64)> = None;
    if let Some((orig_name, mime, ext, bytes)) = prepared_file {
        let fid = laravel::str::uuid().simple().to_string();
        let path = format!(
            "submissions/event-{}/reg-{}-{fid}.{ext}",
            input.event_id, input.registration_id
        );
        storage::put(&path, &bytes)
            .await
            .map_err(|e| SubmissionError::Database(e.to_string()))?;
        new_file_meta = Some((path, orig_name, mime, bytes.len() as i64));
    }

    let new_path_for_cleanup = new_file_meta.as_ref().map(|m| m.0.clone());
    let eid = input.event_id as i64;
    let pid = input.participant_id as i64;
    let rid = input.registration_id as i64;
    let org_id = event.organization_id;

    let tx_outcome: laravel::Result<Result<(i64, Option<String>), SubmissionError>> =
        db::transaction(async |tx| {
            let reg_row = db::query!(
                tx,
                "SELECT id, category_id, participant_id, status FROM registrations WHERE id = {rid} AND event_id = {eid} FOR UPDATE"
            )
            .select_one()
            .await?;
            let Some(reg_row) = reg_row else {
                return Ok(Err(SubmissionError::NotFound));
            };
            let reg_pid: Option<i64> = reg_row.try_get("participant_id")?;
            if reg_pid != Some(pid) {
                return Ok(Err(SubmissionError::NotFound));
            }
            let reg_status: String = reg_row.try_get("status")?;
            if reg_status != "lunas" {
                return Ok(Err(SubmissionError::Forbidden(
                    "Pengumpulan karya hanya terbuka setelah pembayaran disetujui (lunas)."
                        .to_owned(),
                )));
            }
            let cid: i64 = reg_row.try_get("category_id")?;

            let cat_row = db::query!(
                tx,
                "SELECT tenggat_karya FROM categories WHERE id = {cid} AND event_id = {eid} FOR UPDATE"
            )
            .select_one()
            .await?;
            let Some(cat_row) = cat_row else {
                return Ok(Err(SubmissionError::NotFound));
            };
            let tenggat_opt: Option<laravel::time::Timestamp> =
                cat_row.try_get("tenggat_karya")?;
            let Some(tenggat) = tenggat_opt else {
                return Ok(Err(SubmissionError::Conflict(
                    "Kategori ini tidak membuka pengumpulan karya.".to_owned(),
                )));
            };
            if laravel::now().timestamp() > tenggat {
                return Ok(Err(SubmissionError::Conflict(
                    "Tenggat pengumpulan karya telah berakhir dan karya sudah terkunci.".to_owned(),
                )));
            }

            let cur_sub = db::query!(
                tx,
                "SELECT id, berkas_path, berkas_nama_asli, berkas_mime, berkas_ukuran, dikunci_pada FROM submissions WHERE registration_id = {rid} FOR UPDATE"
            )
            .select_one()
            .await?;
            let mut old_path_to_delete: Option<String> = None;
            let (bp, bn, bm, bu): (
                Option<String>,
                Option<String>,
                Option<String>,
                Option<i64>,
            ) = if let Some(ref existing) = cur_sub {
                let locked_at: Option<laravel::time::Timestamp> =
                    existing.try_get("dikunci_pada")?;
                if locked_at.is_some() {
                    return Ok(Err(SubmissionError::Conflict(
                        "Karya sudah dikunci oleh panitia.".to_owned(),
                    )));
                }
                if let Some((ref np, ref nn, ref nm, ns)) = new_file_meta {
                    old_path_to_delete = existing.try_get("berkas_path")?;
                    (Some(np.clone()), Some(nn.clone()), Some(nm.clone()), Some(ns))
                } else {
                    (
                        existing.try_get("berkas_path")?,
                        existing.try_get("berkas_nama_asli")?,
                        existing.try_get("berkas_mime")?,
                        existing.try_get("berkas_ukuran")?,
                    )
                }
            } else if let Some((ref np, ref nn, ref nm, ns)) = new_file_meta {
                (Some(np.clone()), Some(nn.clone()), Some(nm.clone()), Some(ns))
            } else {
                (None, None, None, None)
            };

            let row = db::query!(
                tx,
                "INSERT INTO submissions (registration_id, event_id, category_id, judul, deskripsi, tautan_eksternal, berkas_path, berkas_nama_asli, berkas_mime, berkas_ukuran, dikumpulkan_pada, created_at, updated_at)
                 VALUES ({rid}, {eid}, {cid}, {judul}, {deskripsi}, {tautan_eksternal}, {bp}, {bn}, {bm}, {bu}, {now}, {now}, {now})
                 ON CONFLICT (registration_id) DO UPDATE SET
                   judul = EXCLUDED.judul,
                   deskripsi = EXCLUDED.deskripsi,
                   tautan_eksternal = EXCLUDED.tautan_eksternal,
                   berkas_path = EXCLUDED.berkas_path,
                   berkas_nama_asli = EXCLUDED.berkas_nama_asli,
                   berkas_mime = EXCLUDED.berkas_mime,
                   berkas_ukuran = EXCLUDED.berkas_ukuran,
                   dikumpulkan_pada = EXCLUDED.dikumpulkan_pada,
                   updated_at = EXCLUDED.updated_at
                 RETURNING id"
            )
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg("submission upsert returned no id"))?;
            let sid: i64 = row.try_get("id")?;

            record_activity_tx(
                tx,
                Some(org_id),
                None,
                "submission.saved",
                "registration",
                Some(input.registration_id),
                "Karya peserta dikumpulkan atau diperbarui",
                json!({ "submission_id": sid, "has_file": bp.is_some() }),
            )
            .await?;

            Ok(Ok((sid, old_path_to_delete)))
        })
        .await;

    let (sub_id, old_path) = match tx_outcome {
        Ok(Ok(pair)) => pair,
        Ok(Err(err)) => {
            if let Some(ref p) = new_path_for_cleanup {
                let _ = storage::delete(p).await;
            }
            return Err(err);
        }
        Err(err) => {
            if let Some(ref p) = new_path_for_cleanup {
                let _ = storage::delete(p).await;
            }
            return Err(SubmissionError::Database(err.to_string()));
        }
    };

    if let (Some(old_p), Some(new_p)) = (old_path, new_path_for_cleanup)
        && !old_p.is_empty()
        && old_p != new_p
    {
        let _ = storage::delete(&old_p).await;
    }

    Submission::find(sub_id as u64)
        .await
        .map_err(|e| SubmissionError::Database(e.to_string()))?
        .ok_or(SubmissionError::NotFound)
}
