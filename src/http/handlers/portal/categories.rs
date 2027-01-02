use laravel::http::{Response, header};
use laravel::prelude::*;
use serde_json::Value;

use super::{
    escape_html, font_family_css, format_rupiah, load_branding_and_tokens, portal_scheme,
    render_archive_page, render_portal_nav, resolve_portal_event,
};
use crate::actions::events::{EventPhase, contrast_text_for_hex};
use crate::models::{Category, MediaFile, PriceWave};

pub async fn show(
    session: laravel::session::Session,
    Params((subdomain, slug)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    let (_template_slug, organizer_raw, accent, font, logo_tok, poster_tok) =
        load_branding_and_tokens(&event).await?;

    if phase == EventPhase::Archived {
        let html = render_archive_page(&event.judul, &organizer_raw, &accent, &font);
        return Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"));
    }

    let normalized_slug = slug.trim().to_ascii_lowercase();
    let category = Category::first_where(
        Category::event_id.eq(event.id)
            & Category::slug.eq(Some(normalized_slug))
            & Category::diarsipkan_pada.is_null(),
    )
    .await?
    .or_abort(404)?;

    let waves = PriceWave::query()
        .filter(PriceWave::category_id.eq(category.id))
        .order_by(PriceWave::mulai_pada.asc())
        .get()
        .await?;

    let now_ts = laravel::now().timestamp();
    let mut wave_rows = String::new();
    for w in &waves {
        let status_label = if now_ts < w.mulai_pada {
            "Segera dibuka"
        } else if now_ts > w.berakhir_pada {
            "Ditutup"
        } else {
            "Aktif"
        };
        let w_name = escape_html(&w.nama);
        let w_price = format_rupiah(w.harga);
        let w_range = escape_html(&format!("{} s.d. {}", w.mulai_pada, w.berakhir_pada));
        wave_rows.push_str(&format!(
            r#"<tr><td>{w_name}</td><td>{w_price}</td><td>{w_range}</td><td><span class="badge">{status_label}</span></td></tr>"#
        ));
    }

    let waves_block = if wave_rows.is_empty() {
        format!(
            r#"<p>Biaya pendaftaran: <strong>{}</strong></p>"#,
            format_rupiah(category.harga)
        )
    } else {
        format!(
            r#"<div class="table-wrap"><table><thead><tr><th>Gelombang</th><th>Harga</th><th>Periode (UTC)</th><th>Status</th></tr></thead><tbody>{wave_rows}</tbody></table></div>"#
        )
    };

    let bobot_block = category
        .bobot_penilaian
        .as_ref()
        .and_then(Value::as_array)
        .filter(|arr| !arr.is_empty())
        .map(|arr| {
            let mut items = String::new();
            for item in arr {
                let k = escape_html(item.get("kriteria").and_then(Value::as_str).unwrap_or(""));
                let p = item.get("persen").and_then(Value::as_i64).unwrap_or(0);
                if !k.is_empty() {
                    items.push_str(&format!(r#"<li><span>{k}</span><strong>{p}%</strong></li>"#));
                }
            }
            if items.is_empty() {
                String::new()
            } else {
                format!(r#"<section class="card"><h2>Bobot penilaian</h2><ul class="score-list">{items}</ul></section>"#)
            }
        })
        .unwrap_or_default();

    let remaining = (category.kuota - category.terisi).max(0);
    let before_open = category.buka_pada.is_some_and(|t| now_ts < t);
    let after_close = category.tutup_pada.is_some_and(|t| now_ts > t);
    let no_active_wave = !waves.is_empty()
        && crate::actions::categories::resolve_active_wave(&waves, now_ts).is_none();

    let cat_slug_esc = escape_html(category.slug.as_deref().unwrap_or(""));
    let can_register = phase == EventPhase::Open
        && !after_close
        && !no_active_wave
        && !before_open
        && remaining > 0
        && !cat_slug_esc.is_empty();
    let notice = if phase == EventPhase::GraceReadOnly || after_close {
        r#"<div class="notice" role="status">Pendaftaran ditutup.</div>"#.to_owned()
    } else if before_open {
        r#"<div class="notice" role="status">Pendaftaran segera dibuka.</div>"#.to_owned()
    } else if no_active_wave {
        r#"<div class="notice" role="status">Pendaftaran ditutup.</div>"#.to_owned()
    } else if remaining == 0 {
        r#"<div class="notice" role="status">Kuota penuh.</div>"#.to_owned()
    } else if can_register {
        format!(
            r#"<div style="margin-top:18px;"><a href="/kategori/{cat_slug_esc}/daftar" class="btn-register">Daftar sekarang</a></div>"#
        )
    } else {
        r#"<div class="notice" role="status">Pendaftaran ditutup.</div>"#.to_owned()
    };

    let title = escape_html(&event.judul);
    let cat_name = escape_html(&category.nama);
    let cat_desc = category
        .deskripsi
        .as_deref()
        .map(escape_html)
        .unwrap_or_else(|| "Rincian resmi kategori pendaftaran.".to_owned());
    let organizer = escape_html(&organizer_raw);
    let format_label = if category.jenis == "tim" {
        format!("Tim ({} sampai {} orang)", category.anggota_min, category.anggota_maks)
    } else {
        "Perorangan".to_owned()
    };
    let tenggat_html = category
        .tenggat_karya
        .map(|t| format!("<p><strong>Tenggat karya:</strong> {}</p>", escape_html(&t.to_string())))
        .unwrap_or_default();
    let on_accent = contrast_text_for_hex(&accent);
    let font_css = font_family_css(&font);

    let mascot_tok = match category.image_media_id {
        Some(mid) => MediaFile::find(mid)
            .await?
            .filter(|m| m.is_public && m.organization_id == event.organization_id)
            .map(|m| m.public_token),
        None => None,
    };
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let scheme = portal_scheme();
    let canonical_url = escape_html(&format!(
        "{scheme}://{}.{}/kategori/{cat_slug_esc}",
        event.subdomain, portal_base
    ));
    let og_image_meta = mascot_tok
        .as_deref()
        .or(poster_tok.as_deref())
        .map(|tok| {
            let img_url = escape_html(&format!(
                "{scheme}://{}.{}/media/{tok}",
                event.subdomain, portal_base
            ));
            format!(r#"<meta property="og:image" content="{img_url}">"#)
        })
        .unwrap_or_default();
    let mascot_html = mascot_tok
        .as_deref()
        .map(|tok| {
            let src = escape_html(&format!("/media/{tok}"));
            format!(r#"<img src="{src}" alt="{cat_name}" class="cat-mascot">"#)
        })
        .unwrap_or_default();
    let logo_html = logo_tok
        .as_deref()
        .map(|tok| {
            let src = escape_html(&format!("/media/{tok}"));
            format!(r#"<img src="{src}" alt="Logo {title}" class="brand-logo">"#)
        })
        .unwrap_or_default();
    let account_link = super::participant_auth::participant_nav_link_html(&session, &event).await?;
    let header_html = render_portal_nav(&organizer, &logo_html, "beranda", "", &account_link);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<title>{cat_name} | {title}</title>
<meta property="og:title" content="{cat_name} | {title}">
<meta property="og:description" content="{cat_desc}">
<meta property="og:type" content="website">
<meta property="og:url" content="{canonical_url}">
{og_image_meta}
<meta name="twitter:card" content="summary_large_image">
<style>
:root {{ --accent: {accent}; --on-accent: {on_accent}; --line: #E6E8EB; --muted: #5B6068; --ink: #15171A; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: {font_css}; background: #F6F7F8; color: var(--ink); line-height: 1.6; }}
.container {{ max-width: 820px; margin: 0 auto; padding: 0 20px; }}
.portal-header {{ background: #FFFFFF; border-bottom: 1px solid var(--line); }}
.nav {{ display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 64px; flex-wrap: wrap; padding: 10px 0; }}
.brand {{ display: flex; align-items: center; gap: 10px; font-weight: 600; font-size: 16px; color: var(--ink); text-decoration: none; }}
.brand-logo {{ width: 32px; height: 32px; object-fit: cover; border-radius: 6px; border: 1px solid var(--line); }}
.nav-links {{ display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }}
.nav-link {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 12px; border-radius: 8px; text-decoration: none; color: var(--muted); font-size: 14px; font-weight: 500; }}
.nav-link-active {{ color: var(--accent); background: #EEF2FF; }}
.wrap {{ max-width: 820px; margin: 0 auto; padding: 24px 20px 64px; }}
.back {{ display: inline-flex; align-items: center; min-height: 44px; color: var(--accent); text-decoration: none; font-weight: 500; }}
.card {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 12px; padding: 24px; margin-top: 16px; }}
.cat-mascot {{ width: 96px; height: 96px; object-fit: cover; border-radius: 12px; border: 1px solid var(--line); margin-bottom: 12px; }}
h1 {{ font-size: clamp(26px, 4vw, 38px); line-height: 1.15; margin: 8px 0 12px; }}
h2 {{ font-size: 20px; margin: 0 0 12px; }}
.table-wrap {{ overflow-x: auto; }}
table {{ width: 100%; border-collapse: collapse; font-size: 14px; }}
th, td {{ text-align: left; padding: 10px 8px; border-bottom: 1px solid var(--line); }}
.badge {{ display: inline-block; padding: 3px 8px; border-radius: 999px; background: #EEF2FF; color: var(--accent); font-weight: 600; font-size: 12px; }}
.score-list {{ list-style: none; padding: 0; margin: 0; display: grid; gap: 8px; }}
.score-list li {{ display: flex; justify-content: space-between; border-bottom: 1px solid var(--line); padding-bottom: 6px; }}
.notice {{ background: #F0F4FF; border: 1px solid #C9D8FF; color: #1E3A8A; border-radius: 10px; padding: 14px 16px; margin-top: 16px; }}
.btn-register {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 22px; border-radius: 999px; background: var(--accent); color: var(--on-accent); text-decoration: none; font-weight: 600; font-size: 15px; }}
footer {{ margin-top: 32px; font-size: 13px; color: var(--muted); display: flex; justify-content: space-between; flex-wrap: wrap; gap: 12px; }}
</style>
</head>
<body>
{header_html}
<main class="wrap">
<a href="/" class="back">&larr; Kembali ke {title}</a>
<section class="card">
{mascot_html}
<h1>{cat_name}</h1>
<p style="color:#5B6068;">{cat_desc}</p>
<p><strong>Format:</strong> {format_label} | <strong>Sisa kuota:</strong> {remaining} dari {kuota}</p>
{tenggat_html}
{notice}
</section>
<section class="card">
<h2>Biaya &amp; gelombang</h2>
{waves_block}
</section>
{bobot_block}
<footer>
<span>Diselenggarakan oleh {organizer}</span>
<span>Ranavault</span>
</footer>
</main>
</body>
</html>"##,
        kuota = category.kuota
    );

    Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
}
