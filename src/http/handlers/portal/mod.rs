pub mod announcements;
pub mod categories;
pub mod daftar;
pub mod documents;
pub mod home;
pub mod participant_auth;
pub mod peserta;
pub mod proofs;
pub mod registrations;
pub mod reports;
pub mod status;

use laravel::prelude::*;

use crate::actions::events::{EventPhase, compute_event_phase};
use crate::models::{Event, EventBranding, MediaFile};

pub async fn resolve_portal_event(subdomain: &str) -> laravel::Result<(Event, EventPhase)> {
    let normalized = subdomain.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.contains('.') {
        return Err(laravel::abort(404));
    }

    let event = Event::find_public_by_subdomain(&normalized)
        .await?
        .or_abort(404)?;
    let phase = compute_event_phase(&event, laravel::now().timestamp());
    if matches!(phase, EventPhase::Draft | EventPhase::Blocked) {
        return Err(laravel::abort(404));
    }
    Ok((event, phase))
}

pub async fn resolve_event(subdomain: &str) -> laravel::Result<Event> {
    let (event, _phase) = resolve_portal_event(subdomain).await?;
    Ok(event)
}

pub fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn portal_scheme() -> &'static str {
    let cfg = laravel::config();
    if cfg.app.url.to_ascii_lowercase().starts_with("https://") {
        "https"
    } else {
        "http"
    }
}

pub fn format_rupiah(amount: i32) -> String {
    if amount <= 0 {
        return "Gratis".to_owned();
    }
    let digits = amount.to_string();
    let mut out = String::new();
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("Rp{out}")
}

pub fn font_family_css(font_pasangan: &str) -> &'static str {
    match font_pasangan {
        "geist" => "'Geist', 'Inter', system-ui, -apple-system, sans-serif",
        "instrument_serif" => "'Instrument Serif', Georgia, 'Times New Roman', serif",
        _ => "'Inter', system-ui, -apple-system, sans-serif",
    }
}

pub async fn load_branding_record(event_id: u64) -> laravel::Result<Option<EventBranding>> {
    EventBranding::first_where(EventBranding::event_id.eq(event_id)).await
}

pub fn render_portal_nav(
    organizer_esc: &str,
    logo_html: &str,
    active: &str,
    cta_html: &str,
    account_link_html: &str,
) -> String {
    let cls = |key: &str| {
        if active == key {
            "nav-link nav-link-active"
        } else {
            "nav-link"
        }
    };
    format!(
        r##"<header class="portal-header">
<div class="container nav">
<a href="/" class="brand">{logo_html}<span>{organizer_esc}</span></a>
<nav aria-label="Navigasi portal" class="nav-links">
<a href="/" class="{home_cls}">Beranda</a>
<a href="/dokumen" class="{doc_cls}">Dokumen</a>
<a href="/pengumuman" class="{ann_cls}">Pengumuman</a>
{account_link_html}
{cta_html}
</nav>
</div>
</header>"##,
        home_cls = cls("beranda"),
        doc_cls = cls("dokumen"),
        ann_cls = cls("pengumuman"),
    )
}

pub async fn load_branding_and_tokens(
    event: &Event,
) -> laravel::Result<(String, String, String, String, Option<String>, Option<String>)> {
    let branding = EventBranding::first_where(EventBranding::event_id.eq(event.id)).await?;
    let template_slug = branding
        .as_ref()
        .map(|b| b.template_slug.clone())
        .unwrap_or_else(|| event.jenis.clone());
    let organizer = branding
        .as_ref()
        .and_then(|b| b.nama_penyelenggara.clone())
        .filter(|s| !s.trim().is_empty());
    let organizer_name = match organizer {
        Some(name) => name,
        None => crate::models::Organization::find(event.organization_id)
            .await?
            .map(|o| o.nama)
            .unwrap_or_else(|| "Penyelenggara".to_owned()),
    };
    let accent = branding
        .as_ref()
        .map(|b| b.warna_utama.clone())
        .filter(|c| crate::actions::events::parse_hex_color(c).is_some())
        .unwrap_or_else(|| "#2F5BD8".to_owned());
    let font = branding
        .as_ref()
        .map(|b| b.font_pasangan.clone())
        .unwrap_or_else(|| "inter".to_owned());

    let mut logo_tok = None;
    let mut poster_tok = None;
    if let Some(b) = branding {
        if let Some(id) = b.logo_media_id {
            logo_tok = MediaFile::find(id)
                .await?
                .filter(|m| m.is_public && m.organization_id == event.organization_id)
                .map(|m| m.public_token);
        }
        if let Some(id) = b.poster_media_id {
            poster_tok = MediaFile::find(id)
                .await?
                .filter(|m| m.is_public && m.organization_id == event.organization_id)
                .map(|m| m.public_token);
        }
    }

    Ok((
        template_slug,
        organizer_name,
        accent,
        font,
        logo_tok,
        poster_tok,
    ))
}

pub fn render_archive_page(title_raw: &str, organizer_raw: &str, accent: &str, font: &str) -> String {
    let title = escape_html(title_raw);
    let organizer = escape_html(organizer_raw);
    let on_accent = crate::actions::events::contrast_text_for_hex(accent);
    let font_css = font_family_css(font);

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<title>{title} | Arsip</title>
<meta property="og:title" content="{title}">
<meta property="og:type" content="website">
<style>
:root {{ --accent: {accent}; --on-accent: {on_accent}; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: {font_css}; background: #F6F7F8; color: #15171A; line-height: 1.6; }}
.wrap {{ max-width: 640px; margin: 0 auto; padding: 64px 20px; }}
.card {{ background: #FFFFFF; border: 1px solid #E6E8EB; border-radius: 12px; padding: 32px; }}
h1 {{ font-size: 28px; line-height: 1.2; margin: 0 0 12px; font-weight: 600; }}
p {{ margin: 0 0 16px; color: #5B6068; }}
.tag {{ display: inline-block; font-size: 12px; font-weight: 600; padding: 4px 10px; border-radius: 999px; background: #F0F2F5; color: #15171A; margin-bottom: 16px; }}
.report {{ margin-top: 28px; padding-top: 20px; border-top: 1px solid #E6E8EB; }}
label {{ display: block; font-size: 14px; font-weight: 500; margin-bottom: 6px; color: #15171A; }}
select, textarea, input {{ width: 100%; font-size: 16px; padding: 10px 12px; border: 1px solid #D5D9DF; border-radius: 8px; margin-bottom: 12px; font-family: inherit; }}
button {{ min-height: 44px; padding: 10px 18px; border-radius: 8px; border: 1px solid #D5D9DF; background: #FFFFFF; color: #15171A; font-size: 15px; font-weight: 500; cursor: pointer; }}
button:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
footer {{ margin-top: 24px; font-size: 13px; color: #5B6068; display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
</style>
</head>
<body>
<main class="wrap">
<div class="card">
<span class="tag">Arsip event</span>
<h1>Event ini telah selesai</h1>
<p>Portal pendaftaran untuk <strong>{title}</strong> oleh <strong>{organizer}</strong> telah ditutup dan disimpan sebagai arsip.</p>
<section class="report">
<details>
<summary style="cursor:pointer; font-weight:500; min-height:44px; display:flex; align-items:center;">Laporkan Event</summary>
<form method="post" action="/lapor" style="margin-top:12px;">
<label for="rep-cat">Kategori laporan</label>
<select id="rep-cat" name="kategori_alasan" required>
<option value="penipuan">Dugaan penipuan</option>
<option value="penyamaran">Penyamaran identitas</option>
<option value="konten_terlarang">Konten terlarang</option>
<option value="lainnya">Lainnya</option>
</select>
<label for="rep-reason">Penjelasan</label>
<textarea id="rep-reason" name="alasan" rows="3" required maxlength="1000"></textarea>
<label for="rep-email">Email pelapor (opsional)</label>
<input id="rep-email" name="pelapor_email" type="email" maxlength="255">
<button type="submit">Kirim laporan</button>
</form>
</details>
</section>
</div>
<footer>
<span>Diselenggarakan oleh {organizer}</span>
<span>Didukung oleh Ranavault</span>
</footer>
</main>
</body>
</html>"#
    )
}
