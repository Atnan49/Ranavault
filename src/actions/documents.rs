use std::collections::BTreeMap;

use laravel::db;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::actions::events::{EventActionError, ensure_editable, load_org_event};
use crate::models::{EventDocument, MediaFile};

#[derive(Debug)]
pub enum DocumentError {
    NotFound,
    Validation(&'static str, String),
    Database(String),
}

fn map_event_err(err: EventActionError) -> DocumentError {
    match err {
        EventActionError::NotFound => DocumentError::NotFound,
        EventActionError::Validation(f, m) => DocumentError::Validation(f, m),
        EventActionError::Conflict(m) => DocumentError::Validation("status", m),
        EventActionError::Forbidden(m) => DocumentError::Validation("status", m.to_owned()),
        EventActionError::Database(m) => DocumentError::Database(m),
    }
}

pub fn normalize_group_key(raw: Option<&str>, fallback_judul: &str) -> String {
    let source = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_judul);
    let mut out = String::new();
    let mut last_dash = false;
    for ch in source.trim().to_ascii_lowercase().chars() {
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
        "dokumen".to_owned()
    } else {
        trimmed.chars().take(80).collect()
    }
}

pub async fn create_document_version(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    judul_raw: &str,
    group_key_raw: Option<&str>,
    akses_raw: &str,
    media_file_id: u64,
) -> Result<EventDocument, DocumentError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let judul = judul_raw.trim().to_owned();
    if judul.is_empty() || judul.chars().count() > 140 {
        return Err(DocumentError::Validation(
            "judul",
            "Judul dokumen wajib diisi (maksimal 140 karakter).".to_owned(),
        ));
    }

    let akses = akses_raw.trim().to_ascii_lowercase();
    if !matches!(akses.as_str(), "umum" | "peserta") {
        return Err(DocumentError::Validation(
            "akses",
            "Akses dokumen harus umum atau peserta.".to_owned(),
        ));
    }

    let expect_public = akses == "umum";
    let media_ok = MediaFile::first_where(
        MediaFile::id.eq(media_file_id)
            & MediaFile::organization_id.eq(org_id)
            & MediaFile::is_public.eq(expect_public),
    )
    .await
    .map_err(|e| DocumentError::Database(e.to_string()))?
    .is_some();
    if !media_ok {
        return Err(DocumentError::NotFound);
    }

    let group_key = normalize_group_key(group_key_raw, &judul);
    let eid = event_id as i64;
    let oid = org_id as i64;
    let mid = media_file_id as i64;
    let now = laravel::now();

    let tx_outcome = db::transaction(async |tx| {
        // Serialize version allocation per event and re-check editable status inside tx.
        let locked = db::query!(
            tx,
            "SELECT status FROM events WHERE id = {eid} AND organization_id = {oid} FOR UPDATE"
        )
        .select_one()
        .await?;
        let Some(ev_row) = locked else {
            return Ok(Err(DocumentError::NotFound));
        };
        let status: String = ev_row.try_get("status")?;
        if matches!(status.as_str(), "selesai" | "diblokir") {
            return Ok(Err(DocumentError::Validation(
                "status",
                "Event yang sudah selesai atau diblokir bersifat baca saja.".to_owned(),
            )));
        }

        let existing_akses = db::query!(
            tx,
            "SELECT akses FROM event_documents WHERE event_id = {eid} AND group_key = {group_key} ORDER BY versi DESC LIMIT 1"
        )
        .select_one()
        .await?;
        if let Some(row) = existing_akses {
            let prev: String = row.try_get("akses")?;
            if prev != akses {
                return Ok(Err(DocumentError::Validation(
                    "akses",
                    format!(
                        "Akses versi baru harus sama dengan versi sebelumnya ({prev}) pada kelompok dokumen yang sama."
                    ),
                )));
            }
        }

        // Compute MAX(versi) including archived rows to satisfy UNIQUE(event_id, group_key, versi).
        let max_row = db::query!(
            tx,
            "SELECT COALESCE(MAX(versi), 0) AS max_v FROM event_documents WHERE event_id = {eid} AND group_key = {group_key}"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("max version query failed"))?;
        let next_versi: i32 = max_row.try_get::<i32>("max_v")? + 1;

        let inserted = db::query!(
            tx,
            "INSERT INTO event_documents (event_id, media_file_id, group_key, judul, versi, akses, created_at, updated_at) VALUES ({eid}, {mid}, {group_key}, {judul}, {next_versi}, {akses}, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("event_documents insert returned no id"))?;
        let doc_id: i64 = inserted.try_get("id")?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "document.uploaded",
            "event_document",
            Some(doc_id as u64),
            &format!("Dokumen \"{judul}\" v{next_versi} diunggah"),
            json!({ "event_id": event_id, "group_key": group_key, "versi": next_versi, "akses": akses }),
        )
        .await?;

        Ok::<Result<u64, DocumentError>, laravel::Error>(Ok(doc_id as u64))
    })
    .await
    .map_err(|e| DocumentError::Database(e.to_string()))?;

    let doc_id = tx_outcome?;
    EventDocument::find(doc_id)
        .await
        .map_err(|e| DocumentError::Database(e.to_string()))?
        .ok_or(DocumentError::NotFound)
}

pub async fn archive_document(
    org_id: u64,
    event_id: u64,
    doc_id: u64,
    actor_user_id: u64,
) -> Result<(), DocumentError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let doc = EventDocument::first_where(
        EventDocument::id.eq(doc_id) & EventDocument::event_id.eq(event_id),
    )
    .await
    .map_err(|e| DocumentError::Database(e.to_string()))?
    .ok_or(DocumentError::NotFound)?;

    let did = doc_id as i64;
    let eid = event_id as i64;
    let now = laravel::now();
    let judul = doc.judul;
    let versi = doc.versi;

    db::transaction(async |tx| {
        let affected = db::query!(
            tx,
            "UPDATE event_documents SET diarsipkan_pada = {now}, updated_at = {now}
             WHERE id = {did} AND event_id = {eid} AND diarsipkan_pada IS NULL"
        )
        .update()
        .await?;

        if affected == 1 {
            record_activity_tx(
                tx,
                Some(org_id),
                Some(actor_user_id),
                "document.archived",
                "event_document",
                Some(doc_id),
                &format!("Dokumen \"{judul}\" v{versi} diarsipkan"),
                json!({ "event_id": event_id }),
            )
            .await?;
        }
        Ok::<(), laravel::Error>(())
    })
    .await
    .map_err(|e| DocumentError::Database(e.to_string()))?;

    Ok(())
}

pub async fn find_org_document_for_download(
    org_id: u64,
    event_id: u64,
    doc_id: u64,
) -> laravel::Result<Option<(EventDocument, MediaFile)>> {
    let event = match load_org_event(org_id, event_id).await {
        Ok(e) => e,
        Err(_) => return Ok(None),
    };
    let Some(doc) = EventDocument::first_where(
        EventDocument::id.eq(doc_id) & EventDocument::event_id.eq(event.id),
    )
    .await?
    else {
        return Ok(None);
    };
    let Some(media) = MediaFile::first_where(
        MediaFile::id.eq(doc.media_file_id) & MediaFile::organization_id.eq(org_id),
    )
    .await?
    else {
        return Ok(None);
    };
    Ok(Some((doc, media)))
}

#[derive(Debug, Clone)]
pub struct PublicDocumentEntry {
    pub judul: String,
    pub group_key: String,
    pub versi: i32,
    pub public_token: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub updated_at: String,
}

pub async fn load_public_documents_grouped(
    event_id: u64,
    org_id: u64,
) -> laravel::Result<Vec<(String, Vec<PublicDocumentEntry>)>> {
    let eid = event_id as i64;
    let oid = org_id as i64;
    let rows = db::query!(
        "SELECT ed.group_key, ed.judul, ed.versi, ed.updated_at, mf.public_token, mf.mime_type, mf.size_bytes
         FROM event_documents ed
         INNER JOIN media_files mf ON mf.id = ed.media_file_id
         WHERE ed.event_id = {eid}
           AND ed.akses = 'umum'
           AND ed.diarsipkan_pada IS NULL
           AND mf.is_public = TRUE
           AND mf.organization_id = {oid}
         ORDER BY ed.group_key ASC, ed.versi DESC"
    )
    .select()
    .await?;

    let mut groups: BTreeMap<String, Vec<PublicDocumentEntry>> = BTreeMap::new();
    for row in rows {
        let group_key: String = row.try_get("group_key")?;
        let updated_at: laravel::time::Timestamp = row.try_get("updated_at")?;
        let entry = PublicDocumentEntry {
            judul: row.try_get("judul")?,
            group_key: group_key.clone(),
            versi: row.try_get("versi")?,
            public_token: row.try_get("public_token")?,
            mime_type: row.try_get("mime_type")?,
            size_bytes: row.try_get("size_bytes")?,
            updated_at: updated_at.to_string(),
        };
        groups.entry(group_key).or_default().push(entry);
    }

    Ok(groups.into_iter().collect())
}

pub async fn find_public_document_by_token(
    subdomain: &str,
    token: &str,
) -> laravel::Result<Option<(EventDocument, MediaFile)>> {
    let normalized_sub = subdomain.trim().to_ascii_lowercase();
    let tok = token.trim();
    if normalized_sub.is_empty() || normalized_sub.contains('.') || tok.len() < 16 {
        return Ok(None);
    }

    let row = db::query!(
        "SELECT ed.id AS doc_id, mf.id AS media_id
         FROM event_documents ed
         INNER JOIN events e ON e.id = ed.event_id
         INNER JOIN media_files mf ON mf.id = ed.media_file_id
         WHERE mf.public_token = {tok}
           AND mf.is_public = TRUE
           AND mf.organization_id = e.organization_id
           AND ed.akses = 'umum'
           AND ed.diarsipkan_pada IS NULL
           AND e.subdomain = {normalized_sub}
           AND e.status = 'terbit'
         LIMIT 1"
    )
    .select_one()
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    let doc_id: i64 = row.try_get("doc_id")?;
    let media_id: i64 = row.try_get("media_id")?;
    let Some(doc) = EventDocument::find(doc_id as u64).await? else {
        return Ok(None);
    };
    let Some(media) = MediaFile::find(media_id as u64).await? else {
        return Ok(None);
    };
    Ok(Some((doc, media)))
}

#[derive(Debug, Clone)]
pub struct ParticipantDocumentEntry {
    pub id: u64,
    pub judul: String,
    pub group_key: String,
    pub versi: i32,
    pub mime_type: String,
    pub size_bytes: i64,
    pub updated_at: String,
}

pub async fn load_participant_documents_grouped(
    event_id: u64,
    org_id: u64,
) -> laravel::Result<Vec<(String, Vec<ParticipantDocumentEntry>)>> {
    let eid = event_id as i64;
    let oid = org_id as i64;
    let rows = db::query!(
        "SELECT ed.id, ed.group_key, ed.judul, ed.versi, ed.updated_at, mf.mime_type, mf.size_bytes
         FROM event_documents ed
         INNER JOIN media_files mf ON mf.id = ed.media_file_id
         WHERE ed.event_id = {eid}
           AND ed.akses = 'peserta'
           AND ed.diarsipkan_pada IS NULL
           AND mf.is_public = FALSE
           AND mf.organization_id = {oid}
         ORDER BY ed.group_key ASC, ed.versi DESC"
    )
    .select()
    .await?;

    let mut groups: BTreeMap<String, Vec<ParticipantDocumentEntry>> = BTreeMap::new();
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let group_key: String = row.try_get("group_key")?;
        let updated_at: laravel::time::Timestamp = row.try_get("updated_at")?;
        let entry = ParticipantDocumentEntry {
            id: id as u64,
            judul: row.try_get("judul")?,
            group_key: group_key.clone(),
            versi: row.try_get("versi")?,
            mime_type: row.try_get("mime_type")?,
            size_bytes: row.try_get("size_bytes")?,
            updated_at: updated_at.to_string(),
        };
        groups.entry(group_key).or_default().push(entry);
    }

    Ok(groups.into_iter().collect())
}

pub async fn find_participant_document_for_download(
    event_id: u64,
    org_id: u64,
    doc_id: u64,
) -> laravel::Result<Option<(EventDocument, MediaFile)>> {
    let Some(doc) = EventDocument::first_where(
        EventDocument::id.eq(doc_id)
            & EventDocument::event_id.eq(event_id)
            & EventDocument::akses.eq("peserta")
            & EventDocument::diarsipkan_pada.is_null(),
    )
    .await?
    else {
        return Ok(None);
    };
    let Some(media) = MediaFile::first_where(
        MediaFile::id.eq(doc.media_file_id)
            & MediaFile::organization_id.eq(org_id)
            & MediaFile::is_public.eq(false),
    )
    .await?
    else {
        return Ok(None);
    };
    Ok(Some((doc, media)))
}
