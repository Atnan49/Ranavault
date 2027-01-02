use laravel::db;
use laravel::model::create;
use laravel::storage;

use crate::models::MediaFile;

pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DOCUMENT_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug)]
pub enum MediaError {
    Empty,
    TooLarge,
    UnsupportedFormat,
    Storage(String),
}

pub fn sniff_image_mime(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

pub fn sanitize_original_name(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("berkas")
        .trim();
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .take(120)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "berkas".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub async fn store_event_media(
    org_id: u64,
    original_name: &str,
    bytes: &[u8],
    is_public: bool,
) -> Result<MediaFile, MediaError> {
    if bytes.is_empty() {
        return Err(MediaError::Empty);
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(MediaError::TooLarge);
    }
    let Some((mime_type, ext)) = sniff_image_mime(bytes) else {
        return Err(MediaError::UnsupportedFormat);
    };

    let public_token = laravel::str::random(32);
    let file_id = laravel::str::uuid().simple().to_string();
    let storage_path = format!("media/{org_id}/{file_id}.{ext}");
    let safe_name = sanitize_original_name(original_name);

    storage::put(&storage_path, bytes)
        .await
        .map_err(|err| MediaError::Storage(err.to_string()))?;

    let created = create!(MediaFile {
        organization_id: org_id,
        public_token: &public_token,
        path: &storage_path,
        original_name: &safe_name,
        mime_type,
        size_bytes: bytes.len() as i64,
        is_public,
    })
    .await;

    match created {
        Ok(media) => Ok(media),
        Err(err) => {
            let _ = storage::delete(&storage_path).await;
            Err(MediaError::Storage(err.to_string()))
        }
    }
}

pub fn sniff_document_mime(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else {
        sniff_image_mime(bytes)
    }
}

pub fn ext_for_mime(mime: &str) -> &'static str {
    match mime {
        "application/pdf" => "pdf",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "application/zip" => "zip",
        _ => "bin",
    }
}

pub fn sanitize_title_slug(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .take(64)
        .collect();
    let trimmed = cleaned.trim_matches(['-', '_', '.']);
    if trimmed.is_empty() {
        "dokumen".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn sanitize_file_stem(raw: &str) -> String {
    let base = sanitize_original_name(raw);
    let stem = base
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&base);
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(64)
        .collect();
    let trimmed = cleaned.trim_matches(['-', '_']);
    if trimmed.is_empty() {
        "dokumen".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub async fn store_event_document(
    org_id: u64,
    original_name: &str,
    bytes: &[u8],
    is_public: bool,
) -> Result<MediaFile, MediaError> {
    if bytes.is_empty() {
        return Err(MediaError::Empty);
    }
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(MediaError::TooLarge);
    }
    let Some((mime_type, ext)) = sniff_document_mime(bytes) else {
        return Err(MediaError::UnsupportedFormat);
    };

    let public_token = laravel::str::random(32);
    let file_id = laravel::str::uuid().simple().to_string();
    let storage_path = format!("documents/{org_id}/{file_id}.{ext}");
    let safe_name = sanitize_original_name(original_name);

    storage::put(&storage_path, bytes)
        .await
        .map_err(|err| MediaError::Storage(err.to_string()))?;

    let created = create!(MediaFile {
        organization_id: org_id,
        public_token: &public_token,
        path: &storage_path,
        original_name: &safe_name,
        mime_type,
        size_bytes: bytes.len() as i64,
        is_public,
    })
    .await;

    match created {
        Ok(media) => Ok(media),
        Err(err) => {
            let _ = storage::delete(&storage_path).await;
            Err(MediaError::Storage(err.to_string()))
        }
    }
}

pub async fn find_portal_public_media(
    subdomain: &str,
    token: &str,
) -> laravel::Result<Option<MediaFile>> {
    let normalized_sub = subdomain.trim().to_ascii_lowercase();
    let tok = token.trim();
    if normalized_sub.is_empty() || normalized_sub.contains('.') || tok.len() < 16 {
        return Ok(None);
    }

    let row = db::query!(
        "SELECT mf.id FROM media_files mf
         INNER JOIN events e ON e.subdomain = {normalized_sub}
         LEFT JOIN event_brandings eb ON eb.event_id = e.id
         WHERE mf.public_token = {tok}
           AND mf.is_public = TRUE
           AND mf.organization_id = e.organization_id
           AND e.status IN ('terbit', 'selesai')
           AND NOT EXISTS (SELECT 1 FROM events eq WHERE eq.qris_media_id = mf.id)
           AND NOT EXISTS (SELECT 1 FROM event_documents ed WHERE ed.media_file_id = mf.id)
           AND (
             eb.logo_media_id = mf.id
             OR eb.poster_media_id = mf.id
             OR EXISTS (
               SELECT 1 FROM categories c
               WHERE c.event_id = e.id
                 AND c.diarsipkan_pada IS NULL
                 AND c.image_media_id = mf.id
             )
             OR (
               eb.section_styles_json IS NOT NULL
               AND jsonb_typeof(eb.section_styles_json) = 'object'
               AND EXISTS (
                 SELECT 1 FROM jsonb_each(eb.section_styles_json) kv
                 WHERE jsonb_typeof(kv.value) = 'object'
                   AND kv.value->>'media_token' = mf.public_token
               )
             )
             OR (
               eb.decorations_json IS NOT NULL
               AND jsonb_typeof(eb.decorations_json) = 'object'
               AND EXISTS (
                 SELECT 1 FROM jsonb_each(eb.decorations_json) kv
                 WHERE jsonb_typeof(kv.value) = 'array'
                   AND EXISTS (
                     SELECT 1 FROM jsonb_array_elements(kv.value) el
                     WHERE jsonb_typeof(el) = 'object'
                       AND el->>'media_token' = mf.public_token
                   )
               )
             )
           )
         LIMIT 1"
    )
    .select_one()
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    let id: i64 = row.try_get("id")?;
    MediaFile::find(id as u64).await
}
