use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{HeaderMap, Json, Response, StatusCode, UploadedFile, header};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::documents::{
    DocumentError, archive_document, create_document_version, find_org_document_for_download,
};
use crate::actions::events::{compute_event_phase, ensure_editable, load_org_event};
use crate::actions::media::{MediaError, ext_for_mime, sanitize_file_stem, store_event_document};
use crate::http::middleware::current_active_org;
use crate::models::{EventDocument, MediaFile, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UploadDocumentForm {
    #[validate(required, max_length(140))]
    pub judul: String,
    pub group_key: Option<String>,
    #[validate(required)]
    pub akses: String,
    #[validate(required, max_kilobytes(10240))]
    pub file: UploadedFile,
}

fn map_doc_err(is_inertia: bool, err: DocumentError) -> laravel::Result<Response> {
    match err {
        DocumentError::NotFound => Err(laravel::abort(404)),
        DocumentError::Validation(field, msg) => {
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
        DocumentError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn load_documents_json(event_id: u64, org_id: u64) -> laravel::Result<Vec<Value>> {
    let docs = EventDocument::query()
        .filter(EventDocument::event_id.eq(event_id))
        .order_by(EventDocument::group_key.asc())
        .order_by(EventDocument::versi.desc())
        .get()
        .await?;

    let mut out = Vec::with_capacity(docs.len());
    for doc in docs {
        let media = MediaFile::first_where(
            MediaFile::id.eq(doc.media_file_id) & MediaFile::organization_id.eq(org_id),
        )
        .await?;
        out.push(json!({
            "id": doc.id,
            "group_key": doc.group_key,
            "judul": doc.judul,
            "versi": doc.versi,
            "akses": doc.akses,
            "diarsipkan_pada": doc.diarsipkan_pada.map(|t| t.to_string()),
            "mime_type": media.as_ref().map(|m| m.mime_type.clone()),
            "size_bytes": media.as_ref().map(|m| m.size_bytes).unwrap_or(0),
            "original_name": media.as_ref().map(|m| m.original_name.clone()),
            "updated_at": doc.updated_at.to_string(),
        }));
    }
    Ok(out)
}

pub async fn konten_page(Params(event_id): Params<u64>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let documents = load_documents_json(event.id, active.id).await?;
    let announcements =
        crate::http::handlers::event_announcements::load_announcements_json(event.id).await?;
    let recipient_count_umum =
        crate::actions::announcements::count_announcement_recipients_for_akses(event.id, "umum")
            .await?;
    let recipient_count_peserta =
        crate::actions::announcements::count_announcement_recipients_for_akses(event.id, "peserta")
            .await?;
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let portal_scheme = crate::http::handlers::portal::portal_scheme();
    let phase = compute_event_phase(&event, laravel::now().timestamp());

    Ok(inertia::render(
        "Dashboard/Event/Konten",
        props! {
            "event" => json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "status": event.status,
                "phase": phase.as_str(),
                "mode_akses_peserta": event.mode_akses_peserta,
            }),
            "documents" => documents,
            "announcements" => announcements,
            "recipientCount" => recipient_count_umum,
            "recipientCountUmum" => recipient_count_umum,
            "recipientCountPeserta" => recipient_count_peserta,
            "portalBase" => portal_base,
            "portalScheme" => portal_scheme,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<UploadDocumentForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    let event = match load_org_event(active.id, event_id).await {
        Ok(ev) => ev,
        Err(_) => return Err(laravel::abort(404)),
    };
    if let Err(err) = ensure_editable(&event) {
        let msg = match err {
            crate::actions::events::EventActionError::Validation(_, m) => m,
            crate::actions::events::EventActionError::Forbidden(m) => m.to_owned(),
            crate::actions::events::EventActionError::Conflict(m) => m,
            _ => "Event tidak dapat diubah.".to_owned(),
        };
        return map_doc_err(is_inertia, DocumentError::Validation("status", msg));
    }

    let akses = input.akses.trim().to_ascii_lowercase();
    if !matches!(akses.as_str(), "umum" | "peserta") {
        return map_doc_err(
            is_inertia,
            DocumentError::Validation("akses", "Akses dokumen harus umum atau peserta.".to_owned()),
        );
    }

    let bytes = input
        .file
        .bytes()
        .await
        .map_err(|e| laravel::Error::msg(format!("failed to read uploaded document: {e}")))?;
    let is_public = akses == "umum";

    let saved = match store_event_document(active.id, input.file.client_name(), &bytes, is_public).await
    {
        Ok(m) => m,
        Err(MediaError::Empty) => {
            return map_doc_err(is_inertia, DocumentError::Validation("file", "Berkas kosong.".to_owned()));
        }
        Err(MediaError::TooLarge) => {
            return map_doc_err(
                is_inertia,
                DocumentError::Validation("file", "Ukuran dokumen maksimal 10 MB.".to_owned()),
            );
        }
        Err(MediaError::UnsupportedFormat) => {
            return map_doc_err(
                is_inertia,
                DocumentError::Validation(
                    "file",
                    "Format dokumen tidak didukung. Gunakan PDF, PNG, JPG, atau WebP.".to_owned(),
                ),
            );
        }
        Err(MediaError::Storage(msg)) => return Err(laravel::Error::msg(msg)),
    };

    match create_document_version(
        active.id,
        event_id,
        user.id,
        &input.judul,
        input.group_key.as_deref(),
        &akses,
        saved.id,
    )
    .await
    {
        Ok(doc) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", format!("Dokumen v{} berhasil diunggah.", doc.versi))
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({
                    "id": doc.id,
                    "group_key": doc.group_key,
                    "versi": doc.versi,
                    "akses": doc.akses,
                    "public_token": saved.public_token,
                })))
                .with_status(StatusCode::CREATED))
            }
        }
        Err(err) => {
            let _ = storage::delete(&saved.path).await;
            let mid = saved.id as i64;
            let _ = db::query!("DELETE FROM media_files WHERE id = {mid}")
                .delete()
                .await;
            map_doc_err(is_inertia, err)
        }
    }
}

pub async fn download_app(Params((event_id, doc_id)): Params<(u64, u64)>) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let (doc, media) = find_org_document_for_download(active.id, event_id, doc_id)
        .await?
        .or_abort(404)?;

    let bytes = match storage::get(&media.path).await {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(path = %media.path, error = %err, "organizer document missing in storage");
            return Err(laravel::abort(404));
        }
    };
    let ext = ext_for_mime(&media.mime_type);
    let stem = sanitize_file_stem(&media.original_name);
    let filename = format!("{stem}-v{}.{ext}", doc.versi);

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .with_header(header::CACHE_CONTROL, "private, no-store"))
}

pub async fn archive(
    Authenticated(user): Authenticated<User>,
    Params((event_id, doc_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");

    match archive_document(active.id, event_id, doc_id, user.id).await {
        Ok(()) => Ok(Redirect::back()
            .with("status", "Dokumen diarsipkan.")
            .into_response()),
        Err(err) => map_doc_err(is_inertia, err),
    }
}
