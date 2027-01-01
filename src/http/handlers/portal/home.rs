use laravel::http::{Response, header};
use laravel::prelude::*;
use serde_json::Value;

use super::{
    escape_html, font_family_css, format_rupiah, load_branding_and_tokens, render_archive_page,
    resolve_portal_event,
};
use crate::actions::categories::resolve_active_wave;
use crate::actions::events::{EventPhase, contrast_text_for_hex};
use crate::models::{Category, EventSection, PriceWave, Template};

fn portal_scheme() -> &'static str {
    let app_url = std::env::var("APP_URL").unwrap_or_default();
    if app_url.starts_with("https://") {
        "https"
    } else {
        "http"
    }
}

pub async fn show(Params(subdomain): Params<String>) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    let (template_slug, organizer_raw, accent, font, logo_tok, poster_tok) =
        load_branding_and_tokens(&event).await?;

    if phase == EventPhase::Archived {
        let html = render_archive_page(&event.judul, &organizer_raw, &accent, &font);
        return Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"));
    }

    let template = Template::first_where(Template::slug.eq(&template_slug)).await?;
    let config = template
        .as_ref()
        .map(|t| t.config_json.clone())
        .unwrap_or_else(|| serde_json::json!({}));

    let surface = config
        .get("surface")
        .and_then(Value::as_str)
        .filter(|s| crate::actions::events::parse_hex_color(s).is_some())
        .unwrap_or("#F6F7F8");
    let hero_layout = config
        .get("hero_layout")
        .and_then(Value::as_str)
        .unwrap_or("split_poster");
    let cta_label = escape_html(
        config
            .get("cta_label")
            .and_then(Value::as_str)
            .unwrap_or("Lihat kategori"),
    );

    let sections = EventSection::query()
        .filter(EventSection::event_id.eq(event.id) & EventSection::tampil.eq(true))
        .order_by(EventSection::urutan.asc())
        .get()
        .await?;

    let categories = Category::query()
        .filter(Category::event_id.eq(event.id) & Category::diarsipkan_pada.is_null())
        .order_by(Category::id.asc())
        .get()
        .await?;

    let now_ts = laravel::now().timestamp();
    let mut cat_cards = String::new();
    for cat in &categories {
        let waves = PriceWave::query()
            .filter(PriceWave::category_id.eq(cat.id))
            .order_by(PriceWave::mulai_pada.asc())
            .get()
            .await?;

        let (price_label, wave_note) = if phase == EventPhase::GraceReadOnly {
            ("Ditutup".to_owned(), "Pendaftaran ditutup".to_owned())
        } else if waves.is_empty() {
            (format_rupiah(cat.harga), "Harga reguler".to_owned())
        } else if let Some(active) = resolve_active_wave(&waves, now_ts) {
            (format_rupiah(active.harga), format!("Aktif: {}", escape_html(&active.nama)))
        } else {
            ("Ditutup".to_owned(), "Gelombang ditutup".to_owned())
        };

        let remaining = (cat.kuota - cat.terisi).max(0);
        let cat_name = escape_html(&cat.nama);
        let cat_slug = escape_html(cat.slug.as_deref().unwrap_or(""));
        let quota_label = if phase == EventPhase::GraceReadOnly {
            "Pendaftaran ditutup".to_owned()
        } else if remaining == 0 {
            "Kuota penuh".to_owned()
        } else {
            format!("Sisa {remaining} dari {} kuota", cat.kuota)
        };
        let detail_link = if cat_slug.is_empty() {
            String::new()
        } else {
            format!(
                r#"<a class="cat-link" href="/kategori/{cat_slug}">Detail kategori</a>"#
            )
        };
        let format_label = if cat.jenis == "tim" {
            format!("Tim {} sampai {} orang", cat.anggota_min, cat.anggota_maks)
        } else {
            "Perorangan".to_owned()
        };

        cat_cards.push_str(&format!(
            r#"<article class="cat-card">
<div class="cat-top">
<h3>{cat_name}</h3>
<span class="cat-price">{price_label}</span>
</div>
<p class="cat-meta">{format_label} | {wave_note}</p>
<p class="cat-quota">{quota_label}</p>
{detail_link}
</article>"#
        ));
    }

    if cat_cards.is_empty() {
        cat_cards.push_str(
            r#"<p class="muted">Kategori pendaftaran belum tersedia untuk event ini.</p>"#,
        );
    }

    let mut linimasa_html = String::new();
    let mut faq_html = String::new();
    let mut kontak_html = String::new();

    for section in &sections {
        match section.jenis.as_str() {
            "linimasa" => {
                if let Some(arr) = section.isi_json.as_array()
                    && !arr.is_empty()
                {
                    let mut items = String::new();
                    for item in arr {
                        let judul = escape_html(item.get("judul").and_then(Value::as_str).unwrap_or(""));
                        let tanggal =
                            escape_html(item.get("tanggal").and_then(Value::as_str).unwrap_or(""));
                        if !judul.is_empty() {
                            items.push_str(&format!(
                                r#"<li><span class="tl-date">{tanggal}</span><span class="tl-title">{judul}</span></li>"#
                            ));
                        }
                    }
                    if !items.is_empty() {
                        linimasa_html = format!(
                            r#"<section class="block" id="linimasa"><h2>Linimasa</h2><ul class="timeline">{items}</ul></section>"#
                        );
                    }
                }
            }
            "faq" => {
                if let Some(arr) = section.isi_json.as_array()
                    && !arr.is_empty()
                {
                    let mut items = String::new();
                    for item in arr {
                        let tanya = escape_html(item.get("tanya").and_then(Value::as_str).unwrap_or(""));
                        let jawab = escape_html(item.get("jawab").and_then(Value::as_str).unwrap_or(""));
                        if !tanya.is_empty() {
                            items.push_str(&format!(
                                r#"<details class="faq-item"><summary>{tanya}</summary><p>{jawab}</p></details>"#
                            ));
                        }
                    }
                    if !items.is_empty() {
                        faq_html = format!(
                            r#"<section class="block" id="faq"><h2>Tanya jawab</h2>{items}</section>"#
                        );
                    }
                }
            }
            "kontak" => {
                if let Some(obj) = section.isi_json.as_object() {
                    let mut parts = Vec::new();
                    for (label, key) in [
                        ("Email", "email"),
                        ("WhatsApp", "whatsapp"),
                        ("Instagram", "instagram"),
                    ] {
                        if let Some(v) = obj.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                            parts.push(format!("<li><strong>{label}:</strong> {}</li>", escape_html(v)));
                        }
                    }
                    if !parts.is_empty() {
                        kontak_html = format!(
                            r#"<section class="block" id="kontak"><h2>Kontak panitia</h2><ul class="contact-list">{}</ul></section>"#,
                            parts.join("")
                        );
                    }
                }
            }
            _ => {}
        }
    }

    let kategori_section = format!(
        r#"<section class="block" id="kategori"><h2>Kategori &amp; biaya</h2><div class="cat-grid">{cat_cards}</div></section>"#
    );

    let default_order = ["kategori", "linimasa", "faq", "kontak"];
    let order: Vec<&str> = config
        .get("section_order")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .filter(|v: &Vec<&str>| !v.is_empty())
        .unwrap_or_else(|| default_order.to_vec());

    let mut ordered_sections = String::new();
    for key in order {
        match key {
            "kategori" => ordered_sections.push_str(&kategori_section),
            "linimasa" => ordered_sections.push_str(&linimasa_html),
            "faq" => ordered_sections.push_str(&faq_html),
            "kontak" => ordered_sections.push_str(&kontak_html),
            _ => {}
        }
    }

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let scheme = portal_scheme();
    let canonical_url = escape_html(&format!("{scheme}://{}.{}", event.subdomain, portal_base));
    let title = escape_html(&event.judul);
    let sub_esc = escape_html(&event.subdomain);
    let organizer = escape_html(&organizer_raw);
    let desc_raw = event
        .deskripsi_singkat
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Portal pendaftaran resmi.");
    let desc = escape_html(desc_raw);
    let jadwal = event
        .jadwal_teks
        .as_deref()
        .map(escape_html)
        .unwrap_or_default();
    let lokasi = event.lokasi.as_deref().map(escape_html).unwrap_or_default();

    let og_image_meta = poster_tok
        .as_deref()
        .map(|tok| {
            let img_url = escape_html(&format!("{scheme}://{}.{}/media/{tok}", event.subdomain, portal_base));
            format!(r#"<meta property="og:image" content="{img_url}">"#)
        })
        .unwrap_or_default();

    let logo_html = logo_tok
        .as_deref()
        .map(|tok| {
            let src = escape_html(&format!("/media/{tok}"));
            format!(r#"<img src="{src}" alt="Logo {title}" class="brand-logo">"#)
        })
        .unwrap_or_default();

    let poster_html = poster_tok
        .as_deref()
        .map(|tok| {
            let src = escape_html(&format!("/media/{tok}"));
            format!(r#"<div class="hero-poster"><img src="{src}" alt="Poster {title}"></div>"#)
        })
        .unwrap_or_default();

    let status_banner = if phase == EventPhase::GraceReadOnly {
        r#"<div class="status-banner" role="status">Pendaftaran ditutup. Peserta yang sudah mendaftar sebelum batas waktu masih dapat mengunggah bukti pembayaran sesuai tenggat tagihan.</div>"#
    } else {
        ""
    };

    let meta_line = [
        (!jadwal.is_empty()).then(|| format!("<span>{jadwal}</span>")),
        (!lokasi.is_empty()).then(|| format!("<span>{lokasi}</span>")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" | ");

    let on_accent = contrast_text_for_hex(&accent);
    let font_css = font_family_css(&font);
    let hero_class = if hero_layout == "editorial_band" {
        "hero hero-editorial"
    } else if hero_layout == "open_poster" {
        "hero hero-open"
    } else {
        "hero hero-split"
    };
    let bunny_font = match font.as_str() {
        "geist" => "geist:400,500,600",
        "instrument_serif" => "instrument-serif:400,400i|inter:400,500,600",
        _ => "inter:400,500,600",
    };

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{desc}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{desc}">
<meta property="og:type" content="website">
<meta property="og:url" content="{canonical_url}">
{og_image_meta}
<meta name="twitter:card" content="summary_large_image">
<link rel="preconnect" href="https://fonts.bunny.net">
<link rel="stylesheet" href="https://fonts.bunny.net/css?family={bunny_font}&display=swap">
<style>
:root {{ --accent: {accent}; --on-accent: {on_accent}; --surface: {surface}; --ink: #15171A; --muted: #5B6068; --line: #E6E8EB; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: {font_css}; background: var(--surface); color: var(--ink); line-height: 1.6; }}
.container {{ max-width: 980px; margin: 0 auto; padding: 0 20px; }}
header {{ background: #FFFFFF; border-bottom: 1px solid var(--line); }}
.nav {{ display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 64px; flex-wrap: wrap; padding: 10px 0; }}
.brand {{ display: flex; align-items: center; gap: 10px; font-weight: 600; font-size: 16px; color: var(--ink); text-decoration: none; }}
.brand-logo {{ width: 32px; height: 32px; object-fit: cover; border-radius: 6px; border: 1px solid var(--line); }}
.status-banner {{ background: #FFF4E5; color: #6B3D00; border: 1px solid #F0D2A8; border-radius: 10px; padding: 14px 16px; margin-top: 24px; font-size: 15px; }}
.hero {{ padding: 48px 0 36px; display: grid; gap: 28px; align-items: center; }}
.hero-split {{ grid-template-columns: minmax(0, 1.2fr) minmax(0, 0.8fr); }}
.hero-editorial {{ grid-template-columns: 1fr; border-bottom: 1px solid var(--line); }}
.hero-open {{ grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }}
.hero h1 {{ font-size: clamp(32px, 5vw, 52px); line-height: 1.1; letter-spacing: -0.02em; margin: 0 0 14px; font-weight: 600; }}
.hero-desc {{ font-size: 17px; color: var(--muted); max-width: 60ch; margin: 0 0 16px; }}
.hero-meta {{ font-size: 15px; color: var(--muted); margin: 0 0 24px; }}
.btn-primary {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 10px 20px; border-radius: 8px; background: var(--accent); color: var(--on-accent); text-decoration: none; font-weight: 500; font-size: 15px; }}
.hero-poster img {{ width: 100%; height: auto; border-radius: 12px; border: 1px solid var(--line); display: block; }}
.block {{ margin: 40px 0; }}
.block h2 {{ font-size: 24px; line-height: 1.25; margin: 0 0 18px; font-weight: 600; }}
.cat-grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 16px; }}
.cat-card {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 12px; padding: 20px; display: flex; flex-direction: column; gap: 8px; }}
.cat-top {{ display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }}
.cat-top h3 {{ margin: 0; font-size: 18px; font-weight: 600; }}
.cat-price {{ font-weight: 600; color: var(--accent); white-space: nowrap; }}
.cat-meta, .cat-quota, .muted {{ margin: 0; font-size: 14px; color: var(--muted); }}
.cat-link {{ margin-top: 8px; display: inline-flex; align-items: center; min-height: 44px; color: var(--accent); font-weight: 500; text-decoration: none; }}
.timeline {{ list-style: none; padding: 0; margin: 0; display: grid; gap: 12px; }}
.timeline li {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 10px; padding: 14px 16px; display: flex; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
.tl-date {{ font-size: 14px; color: var(--muted); }}
.tl-title {{ font-weight: 500; }}
.faq-item {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 10px; padding: 12px 16px; margin-bottom: 10px; }}
.faq-item summary {{ cursor: pointer; font-weight: 500; min-height: 44px; display: flex; align-items: center; }}
.faq-item p {{ margin: 6px 0 4px; color: var(--muted); }}
.contact-list {{ list-style: none; margin: 0; background: #FFFFFF; border: 1px solid var(--line); border-radius: 12px; padding: 18px 20px; display: grid; gap: 8px; }}
footer {{ margin-top: 64px; border-top: 1px solid var(--line); background: #FFFFFF; padding: 28px 0; }}
.footer-row {{ display: flex; justify-content: space-between; gap: 16px; flex-wrap: wrap; align-items: center; font-size: 14px; color: var(--muted); }}
.report-box {{ margin-top: 20px; padding-top: 16px; border-top: 1px solid var(--line); }}
label {{ display: block; font-size: 14px; font-weight: 500; margin-bottom: 6px; }}
select, textarea, input {{ width: 100%; max-width: 480px; font-size: 16px; padding: 10px 12px; border: 1px solid #D5D9DF; border-radius: 8px; margin-bottom: 12px; font-family: inherit; }}
button {{ min-height: 44px; padding: 10px 18px; border-radius: 8px; border: 1px solid #D5D9DF; background: #FFFFFF; color: var(--ink); font-size: 15px; font-weight: 500; cursor: pointer; }}
:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
@media (max-width: 720px) {{ .hero-split, .hero-open {{ grid-template-columns: 1fr; }} }}
@media (prefers-reduced-motion: reduce) {{ * {{ transition: none !important; animation: none !important; }} }}
</style>
</head>
<body>
<header>
<div class="container nav">
<a href="/" class="brand">{logo_html}<span>{organizer}</span></a>
<a href="#kategori" class="btn-primary">{cta_label}</a>
</div>
</header>
<main class="container">
{status_banner}
<section class="{hero_class}">
<div>
<h1>{title}</h1>
<p class="hero-desc">{desc}</p>
<p class="hero-meta">{meta_line}</p>
<a href="#kategori" class="btn-primary">{cta_label}</a>
</div>
{poster_html}
</section>
{ordered_sections}
</main>
<footer>
<div class="container">
<div class="footer-row">
<span>Diselenggarakan oleh <strong>{organizer}</strong> ({sub_esc})</span>
<span>Ranavault</span>
</div>
<div class="report-box">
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
</div>
</div>
</footer>
</body>
</html>"##
    );

    Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
}
