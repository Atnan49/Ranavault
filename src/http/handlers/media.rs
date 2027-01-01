use laravel::db;
use laravel::http::{Response, header};
use laravel::prelude::*;
use laravel::storage;

use crate::actions::media::find_portal_public_media;
use crate::http::middleware::current_active_org;
use crate::models::{MediaFile, OrgRole};

pub async fn show_app(Params(token): Params<String>) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let tok = token.trim();
    let oid = active.id as i64;
    let is_manager = matches!(active.role, OrgRole::Pemilik | OrgRole::AdminEvent);

    // Event documents must always be served through the manager-only download route
    // with attachment disposition and no-store caching.
    let row = if is_manager {
        db::query!(
            "SELECT mf.id FROM media_files mf
             WHERE mf.public_token = {tok}
               AND mf.organization_id = {oid}
               AND NOT EXISTS (SELECT 1 FROM event_documents ed WHERE ed.media_file_id = mf.id)
             LIMIT 1"
        )
        .select_one()
        .await?
    } else {
        db::query!(
            "SELECT mf.id FROM media_files mf
             WHERE mf.public_token = {tok}
               AND mf.organization_id = {oid}
               AND NOT EXISTS (SELECT 1 FROM event_documents ed WHERE ed.media_file_id = mf.id)
               AND NOT EXISTS (SELECT 1 FROM events eq WHERE eq.qris_media_id = mf.id)
             LIMIT 1"
        )
        .select_one()
        .await?
    };

    let Some(row) = row else {
        return Err(laravel::abort(404));
    };
    let mid: i64 = row.try_get("id")?;
    let media = MediaFile::find(mid as u64).await?.or_abort(404)?;

    let bytes = match storage::get(&media.path).await {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(path = %media.path, error = %err, "media file missing in storage");
            return Err(laravel::abort(404));
        }
    };
    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(header::CACHE_CONTROL, "private, max-age=300"))
}

pub async fn show_portal(
    Params((subdomain, token)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let media = find_portal_public_media(&subdomain, &token)
        .await?
        .or_abort(404)?;

    let bytes = match storage::get(&media.path).await {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(path = %media.path, error = %err, "portal media file missing in storage");
            return Err(laravel::abort(404));
        }
    };
    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(header::CACHE_CONTROL, "public, max-age=86400"))
}
