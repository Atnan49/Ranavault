use laravel::http::{Response, header};
use laravel::prelude::*;

use super::{
    escape_html, font_family_css, load_branding_and_tokens, render_archive_page, render_portal_nav,
    resolve_portal_event,
};
use crate::actions::events::{EventPhase, contrast_text_for_hex};
use crate::models::Announcement;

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

    let items = Announcement::query()
        .filter(
            Announcement::event_id.eq(event.id)
                & Announcement::akses.eq("umum")
                & Announcement::diterbitkan_pada.is_not_null()
                & Announcement::diarsipkan_pada.is_null(),
        )
        .order_by(Announcement::disematkan.desc())
        .order_by(Announcement::diterbitkan_pada.desc())
        .order_by(Announcement::id.desc())
        .get()
        .await?;

    let mut cards = String::new();
    for item in items {
        let judul = escape_html(&item.judul);
        let date_str = item
            .diterbitkan_pada
            .map(|t| escape_html(&t.to_string().chars().take(10).collect::<String>()))
            .unwrap_or_default();
        let pin_badge = if item.disematkan {
            r#"<span class="badge-pin">Disematkan</span>"#
        } else {
            ""
        };
        let body_html = item
            .isi
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| format!("<p>{}</p>", escape_html(line)))
            .collect::<Vec<_>>()
            .join("");

        cards.push_str(&format!(
            r#"<article class="ann-card">
<div class="ann-head">
<h2>{judul}</h2>
<div class="ann-meta">{pin_badge}<span>{date_str}</span></div>
</div>
<div class="ann-body">{body_html}</div>
</article>"#
        ));
    }

    if cards.is_empty() {
        cards.push_str(
            r#"<div class="ann-card"><p class="muted">Belum ada pengumuman umum untuk event ini.</p></div>"#,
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
    let header_html = render_portal_nav(&organizer, &logo_html, "pengumuman", "", &account_link);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<title>Pengumuman | {title}</title>
<style>
:root {{ --accent: {accent}; --on-accent: {on_accent}; --line: #E6E8EB; --ink: #15171A; --muted: #5B6068; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: {font_css}; background: #F6F7F8; color: var(--ink); line-height: 1.6; }}
.container {{ max-width: 860px; margin: 0 auto; padding: 0 20px; }}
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
.ann-list {{ display: grid; gap: 14px; }}
.ann-card {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 12px; padding: 20px; }}
.ann-head {{ display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; flex-wrap: wrap; margin-bottom: 10px; }}
.ann-card h2 {{ font-size: 18px; margin: 0; }}
.ann-meta {{ display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); }}
.badge-pin {{ display: inline-block; padding: 2px 8px; border-radius: 999px; background: #EEF2FF; color: var(--accent); font-weight: 600; font-size: 12px; }}
.ann-body p {{ margin: 0 0 8px; color: var(--ink); }}
.ann-body p:last-child {{ margin-bottom: 0; }}
.muted {{ margin: 0; color: var(--muted); font-size: 14px; }}
footer {{ border-top: 1px solid var(--line); background: #FFFFFF; padding: 24px 0; font-size: 13px; color: var(--muted); }}
.footer-row {{ display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
</style>
</head>
<body>
{header_html}
<main class="container">
<h1>Pengumuman resmi</h1>
<p class="lead">Kabar terbaru dari panitia {title}.</p>
<div class="ann-list">{cards}</div>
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
