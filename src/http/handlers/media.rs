use laravel::http::{Response, header};
use laravel::prelude::*;
use laravel::storage;

use crate::actions::media::find_portal_public_media;
use crate::http::middleware::current_active_org;
use crate::models::MediaFile;

pub async fn show_app(Params(token): Params<String>) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let tok = token.trim();
    let media = MediaFile::first_where(
        MediaFile::public_token.eq(tok) & MediaFile::organization_id.eq(active.id),
    )
    .await?
    .or_abort(404)?;

    let bytes = storage::get(&media.path).await?;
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

    let bytes = storage::get(&media.path).await?;
    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(header::CACHE_CONTROL, "public, max-age=86400"))
}
