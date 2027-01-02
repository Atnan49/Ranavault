use laravel::http::{Response, header};
use laravel::prelude::*;
use serde_json::Value;

use super::{
    escape_html, font_family_css, format_rupiah, load_branding_and_tokens, load_branding_record,
    portal_scheme, render_archive_page, render_portal_nav, resolve_portal_event,
};
use crate::actions::branding::{find_gradient_preset, normalize_section_order};
use crate::actions::categories::resolve_active_wave;
use crate::actions::documents::load_public_documents_grouped;
use crate::actions::events::{EventPhase, contrast_text_for_hex, parse_hex_color};
use crate::actions::media::ext_for_mime;
use crate::models::{Announcement, Category, EventSection, MediaFile, PriceWave, Template};

fn is_safe_media_token(tok: &str) -> bool {
    tok.len() >= 16
        && tok.len() <= 80
        && tok
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn section_label(istilah: Option<&Value>, key: &str, default: &str) -> String {
    istilah
        .and_then(|v| v.get(key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(escape_html)
        .unwrap_or_else(|| escape_html(default))
}

fn section_is_visible(styles: Option<&Value>, key: &str, section_db_tampil: bool) -> bool {
    if let Some(t) = styles
        .and_then(|s| s.get(key))
        .and_then(|entry| entry.get("tampil"))
        .and_then(Value::as_bool)
    {
        return t;
    }
    section_db_tampil
}

fn build_section_wrapper(
    sec_key: &str,
    styles: Option<&Value>,
    decos: Option<&Value>,
    inner_html: String,
) -> String {
    let style_obj = styles.and_then(|s| s.get(sec_key));
    let mode = style_obj
        .and_then(|v| v.get("mode"))
        .and_then(Value::as_str)
        .unwrap_or("default");

    let mut classes = format!("block block-{sec_key}");
    let mut inline_style = String::new();
    let mut scrim_html = String::new();

    match mode {
        "solid" => {
            if let Some(hex) = style_obj
                .and_then(|v| v.get("warna_latar"))
                .and_then(Value::as_str)
                .filter(|c| parse_hex_color(c).is_some())
            {
                let fg = contrast_text_for_hex(hex);
                let muted = if fg == "#FFFFFF" { "#DCE1E7" } else { "#4E545C" };
                classes.push_str(" block-styled");
                inline_style = format!("background:{hex};color:{fg};--sec-muted:{muted};");
            }
        }
        "gradient" => {
            if let Some(preset_slug) = style_obj.and_then(|v| v.get("preset")).and_then(Value::as_str)
                && let Some(preset) = find_gradient_preset(preset_slug)
            {
                classes.push_str(" block-styled");
                inline_style = format!(
                    "background:{};color:{};--sec-muted:{};",
                    preset.css, preset.text_color, preset.muted_color
                );
            }
        }
        "image" => {
            if let Some(tok) = style_obj
                .and_then(|v| v.get("media_token"))
                .and_then(Value::as_str)
                .filter(|t| is_safe_media_token(t))
            {
                let scrim = style_obj
                    .and_then(|v| v.get("scrim"))
                    .and_then(Value::as_i64)
                    .unwrap_or(65)
                    .clamp(60, 85);
                let alpha = format!("{:.2}", scrim as f64 / 100.0);
                let tok_esc = escape_html(tok);
                classes.push_str(" block-styled block-image");
                inline_style = format!(
                    "background-image:url('/media/{tok_esc}');background-size:cover;background-position:center;color:#FFFFFF;--sec-muted:#E7ECF2;"
                );
                scrim_html = format!(
                    r#"<div class="block-scrim" style="background:rgba(12,15,20,{alpha});" aria-hidden="true"></div>"#
                );
            }
        }
        _ => {}
    }

    let mut deco_html = String::new();
    if let Some(arr) = decos.and_then(|d| d.get(sec_key)).and_then(Value::as_array) {
        for item in arr.iter().take(2) {
            let Some(tok) = item
                .get("media_token")
                .and_then(Value::as_str)
                .filter(|t| is_safe_media_token(t))
            else {
                continue;
            };
            let pos = item
                .get("posisi")
                .and_then(Value::as_str)
                .unwrap_or("kanan_atas");
            let pos_cls = match pos {
                "kiri_atas" => "deco-tl",
                "kiri_bawah" => "deco-bl",
                "kanan_bawah" => "deco-br",
                _ => "deco-tr",
            };
            let motion_cls = if item.get("gerak").and_then(Value::as_str) == Some("lembut") {
                "deco-float"
            } else {
                ""
            };
            let tok_esc = escape_html(tok);
            deco_html.push_str(&format!(
                r#"<img src="/media/{tok_esc}" alt="" aria-hidden="true" class="sec-deco {pos_cls} {motion_cls}">"#
            ));
        }
    }

    let style_attr = if inline_style.is_empty() {
        String::new()
    } else {
        format!(r#" style="{inline_style}""#)
    };

    format!(
        r#"<section class="{classes}" id="{sec_key}"{style_attr}>{scrim_html}{deco_html}<div class="block-inner">{inner_html}</div></section>"#
    )
}

pub async fn show(
    session: laravel::session::Session,
    Params(subdomain): Params<String>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    let (template_slug, organizer_raw, accent, font, logo_tok, poster_tok) =
        load_branding_and_tokens(&event).await?;

    if phase == EventPhase::Archived {
        let html = render_archive_page(&event.judul, &organizer_raw, &accent, &font);
        return Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"));
    }

    let branding = load_branding_record(event.id).await?;
    let gaya_linimasa = branding
        .as_ref()
        .map(|b| b.gaya_linimasa.as_str())
        .filter(|s| matches!(*s, "kartu" | "garis" | "jalur"))
        .unwrap_or("kartu");
    let styles_val = branding.as_ref().map(|b| &b.section_styles_json);
    let decos_val = branding.as_ref().map(|b| &b.decorations_json);
    let istilah_val = branding.as_ref().map(|b| &b.istilah_json);
    let order = normalize_section_order(branding.as_ref().map(|b| &b.section_order_json));

    let template = Template::first_where(Template::slug.eq(&template_slug)).await?;
    let config = template
        .as_ref()
        .map(|t| t.config_json.clone())
        .unwrap_or_else(|| serde_json::json!({}));

    let surface = config
        .get("surface")
        .and_then(Value::as_str)
        .filter(|s| parse_hex_color(s).is_some())
        .unwrap_or("#F6F7F8");
    let hero_layout = config
        .get("hero_layout")
        .and_then(Value::as_str)
        .unwrap_or("split_poster");
    let default_cta = config
        .get("cta_label")
        .and_then(Value::as_str)
        .unwrap_or("Lihat kategori");
    let cta_label = section_label(istilah_val, "cta_label", default_cta);

    let sections = EventSection::query()
        .filter(EventSection::event_id.eq(event.id))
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
        } else if cat.buka_pada.is_some_and(|t| now_ts < t) {
            ("Segera".to_owned(), "Pendaftaran segera dibuka".to_owned())
        } else {
            ("Ditutup".to_owned(), "Gelombang ditutup".to_owned())
        };

        let mascot_html = match cat.image_media_id {
            Some(mid) => match MediaFile::find(mid).await? {
                Some(m) if m.is_public && m.organization_id == event.organization_id => {
                    let src = escape_html(&format!("/media/{}", m.public_token));
                    let alt = escape_html(&cat.nama);
                    format!(r#"<img src="{src}" alt="{alt}" class="cat-mascot">"#)
                }
                _ => String::new(),
            },
            None => String::new(),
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
        let has_active_wave = waves.is_empty() || resolve_active_wave(&waves, now_ts).is_some();
        let before_open = cat.buka_pada.is_some_and(|t| now_ts < t);
        let after_close = cat.tutup_pada.is_some_and(|t| now_ts > t);
        let can_register = phase == EventPhase::Open
            && !cat_slug.is_empty()
            && !before_open
            && !after_close
            && has_active_wave
            && remaining > 0;

        let detail_link = if cat_slug.is_empty() {
            String::new()
        } else if can_register {
            format!(
                r#"<div class="cat-actions"><a class="cat-link" href="/kategori/{cat_slug}">Detail kategori</a><a class="cat-cta" href="/kategori/{cat_slug}/daftar">Daftar sekarang</a></div>"#
            )
        } else {
            let disabled_label = if phase == EventPhase::GraceReadOnly || after_close {
                "Pendaftaran ditutup"
            } else if before_open {
                "Segera dibuka"
            } else if !has_active_wave {
                "Pendaftaran ditutup"
            } else {
                "Kuota penuh"
            };
            format!(
                r#"<div class="cat-actions"><a class="cat-link" href="/kategori/{cat_slug}">Detail kategori</a><span class="cat-cta cat-cta-disabled" aria-disabled="true">{disabled_label}</span></div>"#
            )
        };
        let format_label = if cat.jenis == "tim" {
            format!("Tim {} sampai {} orang", cat.anggota_min, cat.anggota_maks)
        } else {
            "Perorangan".to_owned()
        };

        cat_cards.push_str(&format!(
            r#"<article class="cat-card">
{mascot_html}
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
            "linimasa" if section_is_visible(styles_val, "linimasa", section.tampil) => {
                if let Some(arr) = section.isi_json.as_array()
                    && !arr.is_empty()
                {
                    let mut items = String::new();
                    for item in arr {
                        let judul = escape_html(item.get("judul").and_then(Value::as_str).unwrap_or(""));
                        let tanggal = escape_html(item.get("tanggal").and_then(Value::as_str).unwrap_or(""));
                        if !judul.is_empty() {
                            items.push_str(&format!(
                                r#"<li><span class="tl-dot" aria-hidden="true"></span><span class="tl-date">{tanggal}</span><span class="tl-title">{judul}</span></li>"#
                            ));
                        }
                    }
                    if !items.is_empty() {
                        let heading = section_label(istilah_val, "linimasa_label", "Linimasa");
                        linimasa_html = build_section_wrapper(
                            "linimasa",
                            styles_val,
                            decos_val,
                            format!(r#"<h2>{heading}</h2><ul class="timeline timeline-{gaya_linimasa}">{items}</ul>"#),
                        );
                    }
                }
            }
            "faq" if section_is_visible(styles_val, "faq", section.tampil) => {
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
                        let heading = section_label(istilah_val, "faq_label", "Tanya jawab");
                        faq_html = build_section_wrapper(
                            "faq",
                            styles_val,
                            decos_val,
                            format!(r#"<h2>{heading}</h2>{items}"#),
                        );
                    }
                }
            }
            "kontak" if section_is_visible(styles_val, "kontak", section.tampil) => {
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
                        let heading = section_label(istilah_val, "kontak_label", "Kontak panitia");
                        kontak_html = build_section_wrapper(
                            "kontak",
                            styles_val,
                            decos_val,
                            format!(r#"<h2>{heading}</h2><ul class="contact-list">{}</ul>"#, parts.join("")),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    let kategori_html = if section_is_visible(styles_val, "kategori", true) {
        let heading = section_label(istilah_val, "kategori_label", "Kategori & biaya");
        build_section_wrapper(
            "kategori",
            styles_val,
            decos_val,
            format!(r#"<h2>{heading}</h2><div class="cat-grid">{cat_cards}</div>"#),
        )
    } else {
        String::new()
    };

    let doc_groups = load_public_documents_grouped(event.id, event.organization_id).await?;
    let dokumen_html = if section_is_visible(styles_val, "dokumen", true) && !doc_groups.is_empty() {
        let heading = section_label(istilah_val, "dokumen_label", "Dokumen & panduan");
        let mut items = String::new();
        for (_gkey, entries) in doc_groups.iter().take(4) {
            if let Some(latest) = entries.first() {
                let d_title = escape_html(&latest.judul);
                let d_tok = escape_html(&latest.public_token);
                let d_ext = ext_for_mime(&latest.mime_type).to_ascii_uppercase();
                items.push_str(&format!(
                    r#"<div class="summary-row"><div><strong>{d_title}</strong><span class="meta"> | v{} {d_ext}</span></div><a href="/dokumen/{d_tok}" class="inline-link">Unduh</a></div>"#,
                    latest.versi
                ));
            }
        }
        build_section_wrapper(
            "dokumen",
            styles_val,
            decos_val,
            format!(
                r#"<div class="sec-head"><h2>{heading}</h2><a href="/dokumen" class="inline-link">Lihat semua</a></div><div class="summary-list">{items}</div>"#
            ),
        )
    } else {
        String::new()
    };

    let top_anns = Announcement::query()
        .filter(
            Announcement::event_id.eq(event.id)
                & Announcement::akses.eq("umum")
                & Announcement::diterbitkan_pada.is_not_null()
                & Announcement::diarsipkan_pada.is_null(),
        )
        .order_by(Announcement::disematkan.desc())
        .order_by(Announcement::diterbitkan_pada.desc())
        .order_by(Announcement::id.desc())
        .limit(3)
        .get()
        .await?;
    let pengumuman_html = if section_is_visible(styles_val, "pengumuman", true) && !top_anns.is_empty() {
        let heading = section_label(istilah_val, "pengumuman_label", "Pengumuman terbaru");
        let mut items = String::new();
        for ann in top_anns {
            let a_title = escape_html(&ann.judul);
            let excerpt_raw = if ann.isi.chars().count() > 120 {
                format!("{}...", ann.isi.chars().take(120).collect::<String>())
            } else {
                ann.isi.clone()
            };
            let a_excerpt = escape_html(&excerpt_raw);
            let badge = if ann.disematkan {
                r#"<span class="badge-pin">Disematkan</span> "#
            } else {
                ""
            };
            items.push_str(&format!(
                r#"<div class="summary-row ann-summary"><div><strong>{badge}{a_title}</strong><p class="meta">{a_excerpt}</p></div></div>"#
            ));
        }
        build_section_wrapper(
            "pengumuman",
            styles_val,
            decos_val,
            format!(
                r#"<div class="sec-head"><h2>{heading}</h2><a href="/pengumuman" class="inline-link">Semua pengumuman</a></div><div class="summary-list">{items}</div>"#
            ),
        )
    } else {
        String::new()
    };

    let mut ordered_sections = String::new();
    for key in order {
        match key {
            "kategori" => ordered_sections.push_str(&kategori_html),
            "linimasa" => ordered_sections.push_str(&linimasa_html),
            "dokumen" => ordered_sections.push_str(&dokumen_html),
            "pengumuman" => ordered_sections.push_str(&pengumuman_html),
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
    let jadwal = event.jadwal_teks.as_deref().map(escape_html).unwrap_or_default();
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

    let twitter_meta = if poster_tok.is_some() {
        r#"<meta name="twitter:card" content="summary_large_image">"#
    } else {
        ""
    };
    let kategori_visible = section_is_visible(styles_val, "kategori", true);
    let header_cta = if kategori_visible {
        format!(r##"<a href="#kategori" class="btn-primary">{cta_label}</a>"##)
    } else {
        String::new()
    };
    let hero_cta = if kategori_visible {
        format!(r##"<a href="#kategori" class="btn-primary">{cta_label}</a>"##)
    } else {
        String::new()
    };
    let account_link = super::participant_auth::participant_nav_link_html(&session, &event).await?;
    let header_html =
        render_portal_nav(&organizer, &logo_html, "beranda", &header_cta, &account_link);

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<title>{title}</title>
<meta name="description" content="{desc}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{desc}">
<meta property="og:type" content="website">
<meta property="og:url" content="{canonical_url}">
{og_image_meta}
{twitter_meta}
<link rel="preconnect" href="https://fonts.bunny.net">
<link rel="stylesheet" href="https://fonts.bunny.net/css?family={bunny_font}&display=swap">
<style>
:root {{ --accent: {accent}; --on-accent: {on_accent}; --surface: {surface}; --ink: #15171A; --muted: #5B6068; --line: #E6E8EB; }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; font-family: {font_css}; background: var(--surface); color: var(--ink); line-height: 1.6; }}
.container {{ max-width: 980px; margin: 0 auto; padding: 0 20px; }}
.portal-header {{ background: #FFFFFF; border-bottom: 1px solid var(--line); }}
.nav {{ display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 64px; flex-wrap: wrap; padding: 10px 0; }}
.brand {{ display: flex; align-items: center; gap: 10px; font-weight: 600; font-size: 16px; color: var(--ink); text-decoration: none; }}
.brand-logo {{ width: 32px; height: 32px; object-fit: cover; border-radius: 6px; border: 1px solid var(--line); }}
.nav-links {{ display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }}
.nav-link {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 12px; border-radius: 8px; text-decoration: none; color: var(--muted); font-size: 14px; font-weight: 500; }}
.nav-link-active {{ color: var(--accent); background: #EEF2FF; }}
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
.block {{ margin: 36px 0; position: relative; overflow: hidden; border-radius: 16px; }}
.block-styled {{ padding: 28px; }}
.block-styled .cat-card, .block-styled .summary-row, .block-styled .faq-item, .block-styled .contact-list, .block-styled .timeline-kartu li, .block-styled .timeline-jalur li {{ color: #15171A; }}
.block-styled .timeline-garis .tl-date, .block-styled .muted {{ color: var(--sec-muted, var(--muted)); }}
.block-styled .inline-link {{ color: inherit; text-decoration: underline; }}
.block-scrim {{ position: absolute; inset: 0; pointer-events: none; z-index: 0; }}
.block-inner {{ position: relative; z-index: 1; }}
.sec-deco {{ position: absolute; width: 72px; height: 72px; object-fit: contain; pointer-events: none; z-index: 0; opacity: 0.7; }}
.deco-tl {{ top: 8px; left: 8px; }}
.deco-tr {{ top: 8px; right: 8px; }}
.deco-bl {{ bottom: 8px; left: 8px; }}
.deco-br {{ bottom: 8px; right: 8px; }}
@keyframes rv-float {{ 0%, 100% {{ transform: translateY(0); }} 50% {{ transform: translateY(-6px); }} }}
.deco-float {{ animation: rv-float 5s ease-in-out infinite; }}
.sec-head {{ display: flex; align-items: baseline; justify-content: space-between; gap: 12px; flex-wrap: wrap; margin-bottom: 16px; }}
.block h2 {{ font-size: 24px; line-height: 1.25; margin: 0 0 16px; font-weight: 600; }}
.sec-head h2 {{ margin-bottom: 0; }}
.inline-link {{ color: var(--accent); font-size: 14px; font-weight: 500; text-decoration: none; min-height: 44px; display: inline-flex; align-items: center; }}
.cat-grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(250px, 1fr)); gap: 16px; }}
.cat-card {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 12px; padding: 20px; display: flex; flex-direction: column; gap: 8px; color: var(--ink); }}
.cat-mascot {{ width: 56px; height: 56px; object-fit: cover; border-radius: 10px; border: 1px solid var(--line); }}
.cat-top {{ display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }}
.cat-top h3 {{ margin: 0; font-size: 18px; font-weight: 600; }}
.cat-price {{ font-weight: 600; color: var(--accent); white-space: nowrap; }}
.cat-meta, .cat-quota, .muted, .meta {{ margin: 0; font-size: 14px; color: var(--muted); }}
.cat-link {{ margin-top: 8px; display: inline-flex; align-items: center; min-height: 44px; color: var(--accent); font-weight: 500; text-decoration: none; }}
.cat-actions {{ display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin-top: 8px; }}
.cat-actions .cat-link {{ margin-top: 0; }}
.cat-cta {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 16px; border-radius: 999px; background: var(--accent); color: var(--on-accent); font-weight: 600; font-size: 14px; text-decoration: none; }}
.cat-cta-disabled {{ background: #E6E8EB; color: #5B6068; cursor: not-allowed; }}
.summary-list {{ display: grid; gap: 10px; }}
.summary-row {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 10px; padding: 14px 16px; display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }}
.badge-pin {{ display: inline-block; padding: 2px 8px; border-radius: 999px; background: #EEF2FF; color: var(--accent); font-weight: 600; font-size: 12px; }}
.timeline {{ list-style: none; padding: 0; margin: 0; }}
.timeline-kartu {{ display: grid; gap: 12px; }}
.timeline-kartu li {{ background: #FFFFFF; border: 1px solid var(--line); border-radius: 10px; padding: 14px 16px; display: flex; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
.timeline-kartu .tl-dot {{ display: none; }}
.timeline-garis {{ display: grid; gap: 14px; border-left: 2px solid var(--accent); padding-left: 18px; }}
.timeline-garis li {{ position: relative; display: grid; gap: 2px; }}
.timeline-garis .tl-dot {{ position: absolute; left: -24px; top: 8px; width: 10px; height: 10px; border-radius: 999px; background: var(--accent); }}
.timeline-jalur {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 14px; }}
.timeline-jalur li {{ background: #FFFFFF; border: 1px solid var(--line); border-top: 3px solid var(--accent); border-radius: 10px; padding: 14px 16px; display: grid; gap: 4px; }}
.timeline-jalur .tl-dot {{ display: none; }}
.tl-date {{ font-size: 13px; color: var(--muted); }}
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
@media (max-width: 720px) {{ .hero-split, .hero-open {{ grid-template-columns: 1fr; }} .block-styled {{ padding: 20px; }} }}
@media (prefers-reduced-motion: reduce) {{ * {{ transition: none !important; animation: none !important; }} }}
</style>
</head>
<body>
{header_html}
<main class="container">
{status_banner}
<section class="{hero_class}">
<div>
<h1>{title}</h1>
<p class="hero-desc">{desc}</p>
<p class="hero-meta">{meta_line}</p>
{hero_cta}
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
