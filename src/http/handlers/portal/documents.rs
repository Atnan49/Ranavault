use laravel::http::{Response, header};
use laravel::prelude::*;
use laravel::storage;

use super::{
    escape_html, font_family_css, load_branding_and_tokens, render_archive_page, render_portal_nav,
    resolve_portal_event,
};
use crate::actions::documents::{find_public_document_by_token, load_public_documents_grouped};
use crate::actions::events::{EventPhase, contrast_text_for_hex};
use crate::actions::media::{ext_for_mime, sanitize_title_slug};

fn format_size(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", (bytes + 1023) / 1024)
    } else {
        format!("{bytes} B")
    }
}

pub async fn index(
    session: laravel::session::Session,
    Params(subdomain): Params<String>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    let (_template_slug, organizer_raw, accent, font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;

    if phase == EventPhase::Archived {
        let html = render_archive_page(&event.judul, &organizer_raw, &accent, &font);
        return Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"));
    }

    let groups = load_public_documents_grouped(event.id, event.organization_id).await?;
    let mut cards = String::new();
    for (group_key, entries) in groups {
        let Some((latest, older)) = entries.split_first() else {
            continue;
        };
        let latest_title = escape_html(&latest.judul);
        let latest_tok = escape_html(&latest.public_token);
        let latest_ext = ext_for_mime(&latest.mime_type).to_ascii_uppercase();
        let latest_size = format_size(latest.size_bytes);
        let group_esc = escape_html(&group_key);

        let history_html = if older.is_empty() {
            String::new()
        } else {
            let mut rows = String::new();
            for item in older {
                let t = escape_html(&item.judul);
                let tok = escape_html(&item.public_token);
                let sz = format_size(item.size_bytes);
                let ext = ext_for_mime(&item.mime_type).to_ascii_uppercase();
                rows.push_str(&format!(
                    r#"<li><a href="/dokumen/{tok}">{t} (v{})</a><span class="meta">{ext} | {sz}</span></li>"#,
                    item.versi
                ));
            }
            format!(
                r#"<details class="history"><summary>Riwayat versi ({})</summary><ul>{rows}</ul></details>"#,
                older.len()
            )
        };

        cards.push_str(&format!(
            r#"<article class="doc-card" data-group="{group_esc}">
<div class="doc-top">
<div>
<h2>{latest_title}</h2>
<p class="meta">v{} (terbaru) | {latest_ext} | {latest_size}</p>
</div>
<a href="/dokumen/{latest_tok}" class="btn-primary">Unduh</a>
</div>
{history_html}
</article>"#,
            latest.versi
        ));
    }

    if cards.is_empty() {
        cards.push_str(
            r#"<div class="doc-card"><p class="meta">Belum ada dokumen umum yang dipublikasikan untuk event ini.</p></div>"#,
        );
    }

    let title = escape_html(&event.judul);
    let organizer = escape_html(&organizer_raw);
    let on_accent = contrast_text_for_hex(&accent);
    let font_css = font_family_css(&font);
    let logo_html = logo_tok
        .as_deref()
        .map(|tok| {
            let src = escape_html(&format!("/media/{tok}"));
            format!(r#"<img src="{src}" alt="Logo {title}" class="brand-logo">"#)
        })
        .unwrap_or_default();
    let account_link = super::participant_auth::participant_nav_link_html(&session, &event).await?;
    let header_html = render_portal_nav(&organizer, &logo_html, "dokumen", "", &account_link);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<title>Dokumen | {title}</title>
<style>
:root {{ --accent: {accent}; --on-accent: {on_accent}; --line: #E6E8EB; --ink: #15171A; --muted: #5B6068; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: {font_css}; background: #F6F7F8; color: var(--ink); line-height: 1.6; }}
.container {{ max-width: 920px; margin: 0 auto; padding: 0 20px; }}
.portal-header {{ background: #FFFFFF; border-bottom: 1px solid var(--line); }}
.nav {{ display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 64px; flex-wrap: wrap; padding: 10px 0; }}
.brand {{ display: flex; align-items: center; gap: 10px; font-weight: 600; font-size: 16px; color: var(--ink); text-decoration: none; }}
.brand-logo {{ width: 32px; height: 32px; object-fit: cover; border-radius: 6px; border: 1px solid var(--line); }}
.nav-links {{ display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }}
.nav-link {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 12px; border-radius: 8px; text-decoration: none; color: var(--muted); font-size: 14px; font-weight: 500; }}
.nav-link-active {{ color: var(--accent); background: #EEF2FF; }}
main {{ padding: 36px 0 64px; }}
h1 {{ font-size: clamp(28px, 4vw, 40px); line-height: 1.15; margin: 0 0 8px; }}
.lead {{ color: var(--muted); margin: 0 0 24px; }}
.doc-list {{ display: grid; gap: 14px; }}
.doc-card {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 12px; padding: 20px; }}
.doc-top {{ display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
.doc-card h2 {{ font-size: 18px; margin: 0 0 4px; }}
.meta {{ margin: 0; font-size: 13px; color: var(--muted); }}
.btn-primary {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 18px; border-radius: 8px; background: var(--accent); color: var(--on-accent); text-decoration: none; font-size: 14px; font-weight: 500; }}
.history {{ margin-top: 14px; padding-top: 12px; border-top: 1px solid var(--line); }}
.history summary {{ cursor: pointer; min-height: 44px; display: flex; align-items: center; font-size: 14px; font-weight: 500; color: var(--muted); }}
.history ul {{ list-style: none; padding: 0; margin: 8px 0 0; display: grid; gap: 8px; }}
.history li {{ display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; font-size: 14px; }}
.history a {{ color: var(--accent); text-decoration: none; }}
footer {{ border-top: 1px solid var(--line); background: #FFFFFF; padding: 24px 0; font-size: 13px; color: var(--muted); }}
.footer-row {{ display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
</style>
</head>
<body>
{header_html}
<main class="container">
<h1>Dokumen &amp; panduan</h1>
<p class="lead">Dokumen resmi untuk {title}. Versi terbaru ditampilkan di atas.</p>
<div class="doc-list">{cards}</div>
</main>
<footer>
<div class="container footer-row">
<span>Diselenggarakan oleh {organizer}</span>
<span>Ranavault</span>
</div>
</footer>
</body>
</html>"##
    );

    Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
}

pub async fn download(Params((subdomain, token)): Params<(String, String)>) -> laravel::Result<Response> {
    let (_event, phase) = resolve_portal_event(&subdomain).await?;
    if phase == EventPhase::Archived {
        return Err(laravel::abort(404));
    }

    let (doc, media) = find_public_document_by_token(&subdomain, &token)
        .await?
        .or_abort(404)?;

    let bytes = match storage::get(&media.path).await {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(path = %media.path, error = %err, "public document missing in storage");
            return Err(laravel::abort(404));
        }
    };
    let ext = ext_for_mime(&media.mime_type);
    let stem = sanitize_title_slug(&doc.judul);
    let disposition_kind = if media.mime_type == "application/pdf" {
        "attachment"
    } else {
        "inline"
    };
    let disposition = format!("{disposition_kind}; filename=\"{stem}-v{}.{ext}\"", doc.versi);

    Ok(Response::new(bytes)
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::CONTENT_DISPOSITION, disposition)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header("content-security-policy", "default-src 'none'; frame-ancestors 'none'")
        .with_header("referrer-policy", "no-referrer")
        .with_header(header::CACHE_CONTROL, "public, max-age=300"))
}
