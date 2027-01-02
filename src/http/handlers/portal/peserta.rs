use laravel::http::{Response, StatusCode, UploadedFile, header};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::storage;

use super::participant_auth::current_portal_participant;
use super::{
    escape_html, format_rupiah, load_branding_and_tokens, render_archive_page, resolve_portal_event,
};
use crate::actions::categories::validate_whatsapp_group_url;
use crate::actions::documents::{
    find_participant_document_for_download, load_participant_documents_grouped,
};
use crate::actions::events::EventPhase;
use crate::actions::media::{ext_for_mime, sanitize_file_stem};
use crate::actions::payments::{PaymentActionError, submit_payment_proof_by_token};
use crate::actions::registrations::format_wib_timestamp;
use crate::actions::submissions::{
    SubmissionError, SubmissionFileUpload, UpsertSubmissionInput, upsert_submission_for_participant,
};
use crate::models::{
    Announcement, Category, Event, MediaFile, Payment, Registration, Submission, Team, TeamMember,
};

#[laravel::input]
#[validate(anyone)]
pub struct SubmissionForm {
    pub registration_id: Option<u64>,
    #[serde(default)]
    pub judul: String,
    pub deskripsi: Option<String>,
    pub tautan_eksternal: Option<String>,
    pub berkas: Option<UploadedFile>,
}

#[laravel::input]
#[validate(anyone)]
pub struct PesertaProofForm {
    pub registration_id: Option<u64>,
    pub metode: Option<String>,
    pub bukti_transfer: Option<UploadedFile>,
}

fn query_param(request: &Request, key: &str) -> Option<String> {
    let q = request.uri().query()?;
    q.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            Some(v.to_owned())
        } else {
            None
        }
    })
}

fn no_store_html(html: String, status: StatusCode) -> Response {
    Response::new(html)
        .with_status(status)
        .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer")
}

fn redirect_see_other(location: &str) -> Response {
    Response::new("")
        .with_status(StatusCode::SEE_OTHER)
        .with_header(header::LOCATION, location.to_owned())
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer")
}

fn format_bytes(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", ((bytes + 1023) / 1024).max(1))
    }
}

fn status_pill(status: &str) -> (&'static str, &'static str, &'static str) {
    match status {
        "lunas" => ("Lunas · Terverifikasi", "#A6E8CD", "#0C0C0F"),
        "menunggu_verifikasi" => ("Menunggu Verifikasi", "#FBE180", "#0C0C0F"),
        "menunggu_bayar" => ("Menunggu Pembayaran", "#DAC6F9", "#0C0C0F"),
        "ditolak" => ("Ditolak", "#FCA5A5", "#0C0C0F"),
        "kedaluwarsa" => ("Kedaluwarsa", "#262830", "#FEFFFF"),
        "dibatalkan" => ("Dibatalkan", "#262830", "#FEFFFF"),
        _ => ("Tercatat", "#262830", "#FEFFFF"),
    }
}

fn reg_priority(status: &str) -> u8 {
    match status {
        "lunas" => 0,
        "menunggu_verifikasi" => 1,
        "menunggu_bayar" => 2,
        _ => 3,
    }
}

async fn load_participant_registrations(
    event_id: u64,
    participant_id: u64,
) -> laravel::Result<Vec<Registration>> {
    let mut regs = Registration::query()
        .filter(
            Registration::event_id.eq(event_id)
                & Registration::participant_id.eq(Some(participant_id)),
        )
        .order_by(Registration::created_at.desc())
        .order_by(Registration::id.desc())
        .get()
        .await?;
    regs.sort_by_key(|r| reg_priority(&r.status));
    Ok(regs)
}

fn pick_active_registration<'a>(
    regs: &'a [Registration],
    requested_reg_id: Option<u64>,
) -> Option<&'a Registration> {
    if let Some(req_id) = requested_reg_id {
        if let Some(found) = regs.iter().find(|r| r.id == req_id) {
            return Some(found);
        }
    }
    regs.first()
}

fn render_peserta_error_html(msg: &str, back_href: &str, status: StatusCode) -> Response {
    let msg_esc = escape_html(msg);
    let back_esc = escape_html(back_href);
    let html = format!(
        r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32"><meta name="referrer" content="no-referrer"><title>Tidak dapat diproses</title><style>body{{margin:0;background:#090A0C;color:#FEFFFF;font-family:Inter,system-ui,sans-serif;display:grid;place-items:center;min-height:100dvh;padding:20px}}.card{{max-width:480px;background:#131417;border:1px solid #6E252C;border-radius:12px;padding:28px}}h1{{font-size:22px;margin:0 0 10px;color:#FCA5A5}}p{{color:#AFB0B2;line-height:1.5;margin:0 0 20px}}a{{display:inline-flex;align-items:center;min-height:44px;padding:0 20px;border-radius:999px;background:#FDFDFD;color:#0C0C0F;text-decoration:none;font-weight:600}}</style></head><body><main class="card"><h1>Permintaan tidak dapat diproses</h1><p>{msg_esc}</p><a href="{back_esc}">Kembali ke Dashboard</a></main></body></html>"#
    );
    no_store_html(html, status)
}

fn render_peserta_shell(
    event: &Event,
    organizer_raw: &str,
    logo_tok: Option<&str>,
    heading_raw: &str,
    status_str: &str,
    meta_line: &str,
    switcher_html: &str,
    tabs_html: &str,
    flash_html: &str,
    body_html: &str,
) -> String {
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let title = escape_html(&event.judul);
    let organizer = escape_html(organizer_raw);
    let sub = escape_html(&event.subdomain);
    let host_label = escape_html(&format!("{}.{portal_base}/peserta", event.subdomain));
    let heading = escape_html(heading_raw);
    let (badge_label, badge_bg, badge_fg) = status_pill(status_str);
    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());

    let logo_html = logo_tok
        .map(|lt| {
            let src = escape_html(&format!("/media/{lt}"));
            format!(r#"<img src="{src}" alt="Logo {title}" width="28" height="28" class="brand-logo">"#)
        })
        .unwrap_or_else(|| {
            let initial = organizer_raw
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase().to_string())
                .unwrap_or_else(|| "R".to_owned());
            format!(
                r#"<span class="brand-mark" aria-hidden="true">{}</span>"#,
                escape_html(&initial)
            )
        });

    format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<meta name="referrer" content="no-referrer">
<title>{heading} | Dashboard Peserta | {title}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap" rel="stylesheet">
<style>
:root {{
  --bg: #090A0C; --surface: #131417; --surface-2: #1A1B1D;
  --line: #1E2024; --line-soft: #262830;
  --ink: #FEFFFF; --muted: #AFB0B2;
  --accent: #DAC6F9; --mint: #A6E8CD; --amber: #FBE180;
  --danger: #FCA5A5; --danger-bg: #2A1215;
  --font-serif: 'Instrument Serif', Georgia, serif;
  --font-sans: 'Inter', system-ui, -apple-system, sans-serif;
  --font-mono: 'JetBrains Mono', ui-monospace, monospace;
}}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; background: var(--bg); color: var(--ink); font-family: var(--font-sans); line-height: 1.55; min-height: 100dvh; display: flex; flex-direction: column; overflow-x: hidden; }}
a[href], button:not(:disabled), label {{ cursor: pointer; }}
:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
.topbar {{ border-bottom: 1px solid var(--line); }}
.topbar-in {{ max-width: 1120px; margin: 0 auto; padding: 14px 20px; display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
.brand-link {{ display: inline-flex; align-items: center; gap: 10px; color: var(--ink); text-decoration: none; min-height: 44px; min-width: 0; }}
.brand-logo {{ width: 28px; height: 28px; border-radius: 6px; object-fit: cover; flex-shrink: 0; }}
.brand-mark {{ width: 28px; height: 28px; border-radius: 6px; background: var(--accent); color: #0C0C0F; font-weight: 600; display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }}
.brand-title {{ font-weight: 600; font-size: 15px; }}
.brand-host {{ font-family: var(--font-mono); font-size: 12px; color: var(--muted); overflow-wrap: anywhere; }}
.top-actions {{ display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }}
.top-link {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 10px; color: var(--accent); text-decoration: none; font-size: 14px; font-weight: 500; }}
.btn-logout {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 16px; border-radius: 999px; border: 1px solid var(--line-soft); background: var(--surface); color: var(--ink); font-family: inherit; font-size: 13px; font-weight: 500; }}
.btn-logout:hover {{ border-color: #4A4E5A; }}
.wrap {{ flex: 1; width: 100%; max-width: 1120px; margin: 0 auto; padding: 34px 20px 64px; }}
.hero-row {{ display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
h1 {{ font-family: var(--font-serif); font-size: clamp(34px, 4.5vw, 48px); line-height: 1.08; font-weight: 400; margin: 0; letter-spacing: -0.01em; overflow-wrap: anywhere; }}
.pill {{ display: inline-flex; align-items: center; padding: 6px 14px; border-radius: 999px; font-size: 13px; font-weight: 600; background: {badge_bg}; color: {badge_fg}; white-space: nowrap; }}
.meta-line {{ font-family: var(--font-mono); font-size: 13px; color: var(--muted); margin: 10px 0 0; overflow-wrap: anywhere; }}
.switcher {{ margin-top: 16px; display: flex; flex-wrap: wrap; gap: 8px; }}
.switcher a {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 14px; border-radius: 999px; border: 1px solid var(--line-soft); background: var(--surface); color: var(--muted); text-decoration: none; font-size: 13px; }}
.switcher a.active {{ background: var(--accent); color: #0C0C0F; border-color: var(--accent); font-weight: 600; }}
.tabbar {{ display: flex; gap: 24px; border-bottom: 1px solid var(--line); margin: 24px 0 28px; overflow-x: auto; }}
.tab {{ display: inline-flex; align-items: center; min-height: 48px; color: var(--muted); text-decoration: none; font-size: 14px; font-weight: 500; border-bottom: 2px solid transparent; white-space: nowrap; }}
.tab.active {{ color: var(--ink); border-bottom-color: var(--ink); font-weight: 600; }}
.grid-main {{ display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 32px; align-items: start; }}
.grid-2 {{ display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 20px; }}
.grid-3 {{ display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 18px; }}
.card {{ background: var(--surface); border: 1px solid var(--line); border-radius: 16px; padding: 22px; min-width: 0; }}
.card-danger {{ border-color: #6E252C; background: var(--danger-bg); }}
.sec-title {{ font-family: var(--font-serif); font-size: 28px; line-height: 1.15; font-weight: 400; margin: 0 0 14px; }}
.sec-head {{ display: flex; align-items: baseline; justify-content: space-between; gap: 12px; flex-wrap: wrap; margin-bottom: 14px; }}
.sec-head .sec-title {{ margin: 0; }}
.deadline {{ font-family: var(--font-mono); font-size: 12px; color: var(--amber); }}
.wa-banner {{ background: var(--accent); color: #0C0C0F; border-radius: 16px; padding: 22px 24px; margin-bottom: 28px; display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
.wa-title {{ font-family: var(--font-serif); font-size: 28px; line-height: 1.15; margin: 0; color: #0C0C0F; font-style: italic; }}
.wa-sub {{ font-size: 13px; margin: 4px 0 0; color: #262133; }}
.btn-wa {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 20px; border-radius: 999px; background: #0C0C0F; color: #FEFFFF; text-decoration: none; font-size: 14px; font-weight: 600; flex-shrink: 0; }}
.field {{ margin-bottom: 14px; }}
.field label {{ display: block; font-size: 13px; color: var(--muted); margin-bottom: 6px; font-weight: 500; }}
.input {{ width: 100%; min-height: 46px; border-radius: 10px; border: 1px solid var(--line-soft); background: var(--bg); color: var(--ink); font-family: inherit; font-size: 16px; padding: 10px 14px; }}
.textarea {{ min-height: 88px; resize: vertical; }}
.file-box {{ display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; border: 1px solid var(--line-soft); background: var(--surface); border-radius: 10px; padding: 14px 16px; margin-bottom: 14px; }}
.file-name {{ font-family: var(--font-mono); font-size: 13px; color: var(--ink); overflow-wrap: anywhere; }}
.file-meta {{ font-size: 12px; color: var(--mint); margin: 3px 0 0; }}
.file-input {{ width: 100%; color: var(--ink); font-size: 16px; min-height: 44px; margin-top: 6px; }}
.btn-white {{ display: inline-flex; align-items: center; justify-content: center; min-height: 46px; padding: 0 24px; border-radius: 999px; border: none; background: #FDFDFD; color: #0C0C0F; font-family: inherit; font-size: 14px; font-weight: 600; text-decoration: none; }}
.btn-white:hover {{ background: #E9E9EC; }}
.btn-mint {{ display: inline-flex; align-items: center; justify-content: center; min-height: 46px; padding: 0 22px; border-radius: 999px; border: none; background: var(--mint); color: #0C0C0F; font-family: inherit; font-size: 14px; font-weight: 600; text-decoration: none; }}
.btn-ghost {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 18px; border-radius: 999px; border: 1px solid var(--line-soft); background: transparent; color: var(--ink); font-family: inherit; font-size: 14px; font-weight: 500; text-decoration: none; }}
.link-accent {{ color: var(--accent); text-decoration: none; font-size: 14px; font-weight: 500; min-height: 44px; display: inline-flex; align-items: center; }}
.row {{ display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 12px 0; border-bottom: 1px solid var(--line); font-size: 14px; }}
.row:last-child {{ border-bottom: none; }}
.row-label {{ color: var(--muted); }}
.row-mono {{ font-family: var(--font-mono); font-size: 13px; text-align: right; color: var(--ink); overflow-wrap: anywhere; }}
.badge-role {{ display: inline-block; padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 600; }}
.badge-ketua {{ background: var(--accent); color: #0C0C0F; }}
.badge-anggota {{ border: 1px solid var(--line-soft); color: var(--ink); }}
.badge-lock {{ display: inline-block; padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 600; background: var(--line-soft); color: var(--amber); }}
.flash-ok {{ border: 1px solid var(--mint); background: rgba(166,232,205,0.1); color: var(--mint); border-radius: 10px; padding: 12px 14px; margin-bottom: 18px; font-size: 14px; }}
.flash-err {{ border: 1px solid #6E252C; background: var(--danger-bg); color: var(--danger); border-radius: 10px; padding: 12px 14px; margin-bottom: 18px; font-size: 14px; }}
.doc-item {{ padding: 18px 0; border-bottom: 1px solid var(--line); display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
.doc-item:last-child {{ border-bottom: none; }}
.doc-title {{ font-size: 18px; font-weight: 500; margin: 0; }}
.doc-sub {{ font-size: 13px; color: var(--muted); margin: 4px 0 0; font-family: var(--font-mono); }}
.qris-img {{ width: 200px; height: 200px; object-fit: contain; border-radius: 10px; background: #FFFFFF; padding: 8px; margin-top: 10px; }}
.muted {{ color: var(--muted); font-size: 14px; }}
.divider-top {{ border-top: 1px solid var(--line); margin-top: 28px; padding-top: 24px; }}
.footer {{ border-top: 1px solid var(--line); }}
.footer-in {{ max-width: 1120px; margin: 0 auto; padding: 18px 20px; display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; font-size: 13px; color: var(--muted); }}
.footer a {{ color: var(--muted); text-decoration: none; display: inline-flex; align-items: center; min-height: 44px; }}
.footer a.report {{ color: var(--danger); }}
@media (max-width: 860px) {{
  .grid-main, .grid-2, .grid-3 {{ grid-template-columns: minmax(0, 1fr); gap: 20px; }}
  .brand-host {{ display: none; }}
}}
</style>
</head>
<body>
<header class="topbar">
<div class="topbar-in">
<a href="/" class="brand-link">
{logo_html}
<span class="brand-title">{title}</span>
<span class="brand-host">{host_label}</span>
</a>
<div class="top-actions">
<a href="/" class="top-link">&larr; Beranda Event</a>
<form method="post" action="/keluar-peserta" style="margin:0;">
<input type="hidden" name="_token" value="{csrf_esc}">
<button type="submit" class="btn-logout">Keluar</button>
</form>
</div>
</div>
</header>

<main class="wrap">
{flash_html}
<div class="hero-row">
<h1>{heading}</h1>
<span class="pill">{badge_label}</span>
</div>
<p class="meta-line">{meta_line}</p>
{switcher_html}
<nav class="tabbar" aria-label="Menu dashboard peserta">
{tabs_html}
</nav>
{body_html}
</main>

<footer class="footer">
<div class="footer-in">
<span>{organizer} &middot; {sub}.{portal_base}</span>
<a href="/#lapor" class="report">Laporkan Event</a>
</div>
</footer>
</body>
</html>"##
    )
}

pub async fn show(
    session: Session,
    Params(subdomain): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    let (_tpl, organizer_raw, accent, font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
    if phase == EventPhase::Archived {
        return Ok(no_store_html(
            render_archive_page(&event.judul, &organizer_raw, &accent, &font),
            StatusCode::OK,
        ));
    }
    if event.mode_akses_peserta != "dengan_akun" {
        let html = format!(
            r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32"><title>Dashboard tanpa akun</title><style>body{{margin:0;background:#090A0C;color:#FEFFFF;font-family:Inter,system-ui,sans-serif;display:grid;place-items:center;min-height:100dvh;padding:20px}}.card{{max-width:480px;background:#131417;border:1px solid #1E2024;border-radius:16px;padding:28px}}h1{{font-size:24px;margin:0 0 10px}}p{{color:#AFB0B2;line-height:1.5;margin:0 0 20px}}a{{display:inline-flex;align-items:center;min-height:44px;padding:0 20px;border-radius:999px;background:#FDFDFD;color:#0C0C0F;text-decoration:none;font-weight:600}}</style></head><body><main class="card"><h1>Pendaftaran tanpa akun</h1><p>Event ini menggunakan tautan status yang dikirim ke email Anda, tanpa akun peserta.</p><a href="/">Kembali ke Beranda Event</a></main></body></html>"#
        );
        return Ok(no_store_html(html, StatusCode::OK));
    }

    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Ok(redirect_see_other("/masuk"));
    };

    let regs = load_participant_registrations(event.id, participant.id).await?;
    let requested_reg = query_param(&request, "reg").and_then(|v| v.parse::<u64>().ok());
    let tab = match query_param(&request, "tab").as_deref() {
        Some("anggota") => "anggota",
        Some("pembayaran") => "pembayaran",
        Some("dokumen") => "dokumen",
        _ => "karya",
    };

    let flash_html = if query_param(&request, "karya").as_deref() == Some("tersimpan") {
        r#"<div class="flash-ok" role="status">Karya berhasil disimpan.</div>"#
    } else if query_param(&request, "bukti").as_deref() == Some("terkirim") {
        r#"<div class="flash-ok" role="status">Bukti transfer diterima. Panitia akan memverifikasi pembayaran Anda.</div>"#
    } else {
        ""
    };

    let has_any_lunas = regs.iter().any(|r| r.status == "lunas");
    let Some(reg) = pick_active_registration(&regs, requested_reg) else {
        let tabs_html = r#"<a href="/peserta" class="tab active">Ringkasan</a>"#;
        let body = r#"<div class="card"><h2 class="sec-title">Belum ada pendaftaran</h2><p class="muted">Anda belum terdaftar di kategori mana pun pada event ini.</p><a href="/#kategori" class="btn-white" style="margin-top:12px;">Lihat Kategori &amp; Daftar</a></div>"#;
        let email_esc = escape_html(&participant.email);
        let html = render_peserta_shell(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            &participant.nama,
            "tercatat",
            &email_esc,
            "",
            tabs_html,
            flash_html,
            body,
        );
        return Ok(no_store_html(html, StatusCode::OK));
    };

    let category = Category::find(reg.category_id).await?;
    let team = Team::first_where(Team::registration_id.eq(reg.id)).await?;
    let members = if let Some(ref t) = team {
        TeamMember::query()
            .filter(TeamMember::team_id.eq(t.id))
            .order_by(TeamMember::urutan.asc())
            .order_by(TeamMember::id.asc())
            .get()
            .await?
    } else {
        Vec::new()
    };
    let payments = Payment::query()
        .filter(Payment::registration_id.eq(reg.id))
        .order_by(Payment::id.desc())
        .get()
        .await?;
    let submission = Submission::first_where(Submission::registration_id.eq(reg.id)).await?;

    let heading_raw = team
        .as_ref()
        .map(|t| t.nama_tim.as_str())
        .unwrap_or(reg.nama.as_str());
    let cat_name_raw = category
        .as_ref()
        .map(|c| c.nama.as_str())
        .unwrap_or("-");
    let cat_name = escape_html(cat_name_raw);
    let cat_slug = category
        .as_ref()
        .and_then(|c| c.slug.as_deref())
        .map(escape_html)
        .unwrap_or_default();
    let nomor_esc = escape_html(reg.nomor_pendaftaran.as_deref().unwrap_or("-"));
    let instansi_esc = escape_html(
        team.as_ref()
            .map(|t| t.asal_instansi.as_str())
            .or(reg.asal_instansi.as_deref())
            .unwrap_or("-"),
    );
    let meta_line = format!("{cat_name} &middot; {nomor_esc} &middot; {instansi_esc}");
    let reg_q = format!("&reg={}", reg.id);

    let switcher_html = if regs.len() > 1 {
        let mut links = String::new();
        for r in &regs {
            let label = escape_html(
                r.nomor_pendaftaran
                    .as_deref()
                    .unwrap_or("Pendaftaran"),
            );
            let cls = if r.id == reg.id { "active" } else { "" };
            links.push_str(&format!(
                r#"<a href="/peserta?tab={tab}&reg={}" class="{cls}">{label}</a>"#,
                r.id
            ));
        }
        format!(r#"<div class="switcher" aria-label="Pilih pendaftaran">{links}</div>"#)
    } else {
        String::new()
    };

    let anggota_label = if team.is_some() {
        format!("Anggota Tim ({})", members.len())
    } else {
        "Data Peserta".to_owned()
    };
    let tabs_html = format!(
        r#"<a href="/peserta?tab=karya{reg_q}" class="tab {t1}">Karya &amp; Ringkasan</a>
<a href="/peserta?tab=anggota{reg_q}" class="tab {t2}">{anggota_label}</a>
<a href="/peserta?tab=pembayaran{reg_q}" class="tab {t3}">Pembayaran</a>
<a href="/peserta?tab=dokumen{reg_q}" class="tab {t4}">Dokumen Khusus</a>"#,
        t1 = if tab == "karya" { "active" } else { "" },
        t2 = if tab == "anggota" { "active" } else { "" },
        t3 = if tab == "pembayaran" { "active" } else { "" },
        t4 = if tab == "dokumen" { "active" } else { "" },
    );

    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
    let now_ts = laravel::now().timestamp();
    let jadwal_esc = event.jadwal_teks.as_deref().map(escape_html).unwrap_or_else(|| "-".to_owned());
    let lokasi_esc = event.lokasi.as_deref().map(escape_html).unwrap_or_else(|| "-".to_owned());

    let body_html = match tab {
        "anggota" => {
            if let Some(ref _t) = team {
                let mut cards = String::new();
                for m in &members {
                    let mn = escape_html(&m.nama);
                    let me = escape_html(&m.email);
                    let mw = escape_html(&m.whatsapp);
                    let (role_label, role_cls) = if m.peran == "ketua" {
                        ("Ketua", "badge-ketua")
                    } else {
                        ("Anggota", "badge-anggota")
                    };
                    cards.push_str(&format!(
                        r#"<div class="card">
<h2 style="font-family:var(--font-serif);font-size:26px;font-weight:400;margin:0 0 8px;">{mn}</h2>
<span class="badge-role {role_cls}">{role_label}</span>
<div style="margin-top:16px;">
<div class="row"><span class="row-label">Email</span><span class="row-mono">{me}</span></div>
<div class="row"><span class="row-label">WhatsApp</span><span class="row-mono">{mw}</span></div>
</div>
</div>"#
                    ));
                }
                format!(
                    r#"<div class="grid-3">{cards}</div>
<p class="muted" style="margin-top:20px;">Data anggota terkunci setelah pendaftaran tercatat. Hubungi panitia untuk mengganti anggota.</p>"#
                )
            } else {
                let rn = escape_html(&reg.nama);
                let re = escape_html(&reg.email);
                let rw = escape_html(reg.whatsapp.as_deref().unwrap_or("-"));
                format!(
                    r#"<div class="card" style="max-width:520px;">
<h2 class="sec-title">{rn}</h2>
<div class="row"><span class="row-label">Email</span><span class="row-mono">{re}</span></div>
<div class="row"><span class="row-label">WhatsApp</span><span class="row-mono">{rw}</span></div>
<div class="row"><span class="row-label">Asal instansi</span><span class="row-mono">{instansi_esc}</span></div>
</div>"#
                )
            }
        }
        "pembayaran" => {
            let total_amount = reg.harga_saat_daftar + reg.kode_unik;
            let harga_str = format_rupiah(reg.harga_saat_daftar);
            let total_str = format_rupiah(total_amount);
            let kode_str = format!("{:03}", reg.kode_unik);
            let latest_pay = payments.first();
            let is_past_deadline = now_ts >= reg.kedaluwarsa_pada;

            let right_card = if reg.status == "menunggu_bayar" && !is_past_deadline {
                let rek_esc = escape_html(event.rekening_nomor.as_deref().unwrap_or("-"));
                let bank_line = match (
                    event.bank_nama.as_deref(),
                    event.rekening_atas_nama.as_deref(),
                ) {
                    (Some(b), Some(an)) if !b.trim().is_empty() => {
                        format!("{} &middot; a.n. {}", escape_html(b), escape_html(an))
                    }
                    (Some(b), None) if !b.trim().is_empty() => escape_html(b),
                    _ => "Rekening panitia".to_owned(),
                };
                let qris_html = if event.qris_media_id.is_some() {
                    format!(
                        r#"<div style="margin-top:14px;"><p class="muted" style="margin:0;">Atau pindai QRIS:</p><img src="/peserta/pembayaran/qris?reg={}" alt="Kode QRIS pembayaran" width="200" height="200" class="qris-img"></div>"#,
                        reg.id
                    )
                } else {
                    String::new()
                };
                let deadline_str = format_wib_timestamp(reg.kedaluwarsa_pada);
                format!(
                    r#"<div class="card">
<h2 class="sec-title">Unggah bukti transfer</h2>
<p class="muted" style="margin:0 0 12px;">{bank_line}<br><span style="font-family:var(--font-mono);color:var(--ink);font-size:16px;">{rek_esc}</span></p>
<p class="muted" style="margin:0 0 12px;">Tenggat: {deadline_str}</p>
{qris_html}
<form method="post" action="/peserta/pembayaran/unggah-bukti" enctype="multipart/form-data" style="margin-top:16px;">
<input type="hidden" name="_token" value="{csrf_esc}">
<input type="hidden" name="registration_id" value="{rid}">
<div class="field"><label for="p-metode">Metode pembayaran</label><select id="p-metode" name="metode" class="input"><option value="transfer_bank">Transfer Bank</option><option value="qris">QRIS</option></select></div>
<div class="field"><label for="p-bukti">Berkas bukti (PDF, PNG, JPG, WebP, maks. 5 MB)</label><input id="p-bukti" name="bukti_transfer" type="file" required accept=".pdf,.png,.jpg,.jpeg,.webp" class="file-input"></div>
<button type="submit" class="btn-mint">Kirim Bukti Transfer</button>
</form>
</div>"#,
                    rid = reg.id
                )
            } else if reg.status == "ditolak" {
                let reason = latest_pay
                    .and_then(|p| p.alasan_tolak.as_deref())
                    .map(escape_html)
                    .unwrap_or_else(|| "Bukti pembayaran belum sesuai ketentuan panitia.".to_owned());
                let retry_btn = if !cat_slug.is_empty() {
                    format!(r#"<a href="/kategori/{cat_slug}/daftar" class="btn-white" style="margin-top:12px;">Daftar ulang</a>"#)
                } else {
                    String::new()
                };
                format!(
                    r#"<div class="card card-danger"><h2 class="sec-title" style="color:var(--danger);">Pembayaran ditolak</h2><p style="margin:0;">{reason}</p>{retry_btn}</div>"#
                )
            } else if let Some(pay) = latest_pay {
                let file_row = if !pay.berkas_bukti.is_empty() {
                    format!(
                        r#"<div class="file-box"><div><div class="file-name">bukti-{pid}</div><p class="file-meta">Tersimpan privat</p></div><a href="/peserta/pembayaran/{pid}/bukti" class="link-accent">Lihat</a></div>"#,
                        pid = pay.id
                    )
                } else {
                    r#"<p class="muted">Kategori gratis, tidak ada berkas bukti.</p>"#.to_owned()
                };
                let uploaded_str = format_wib_timestamp(pay.created_at);
                let checked_row = pay
                    .diperiksa_pada
                    .map(|ts| {
                        format!(
                            r#"<div class="row"><span class="row-label">Disetujui</span><span class="row-mono" style="color:var(--mint);">{}</span></div>"#,
                            format_wib_timestamp(ts)
                        )
                    })
                    .unwrap_or_default();
                format!(
                    r#"<div class="card"><h2 class="sec-title">Bukti transfer</h2>{file_row}<div class="row"><span class="row-label">Diunggah</span><span class="row-mono">{uploaded_str}</span></div>{checked_row}</div>"#
                )
            } else {
                r#"<div class="card"><h2 class="sec-title">Bukti transfer</h2><p class="muted">Belum ada bukti pembayaran tercatat.</p></div>"#.to_owned()
            };

            let left_title = match reg.status.as_str() {
                "lunas" => "Pembayaran disetujui",
                "menunggu_verifikasi" => "Menunggu verifikasi panitia",
                "ditolak" => "Pembayaran ditolak",
                _ => "Rincian tagihan",
            };
            format!(
                r#"<div class="grid-2">
<div class="card">
<h2 class="sec-title">{left_title}</h2>
<div class="row"><span class="row-label">{cat_name}</span><span class="row-mono">{harga_str}</span></div>
<div class="row"><span class="row-label">Kode unik</span><span class="row-mono">{kode_str}</span></div>
<div class="row"><span class="row-label">Biaya platform</span><span class="row-mono">Rp0</span></div>
<div class="row" style="padding-top:16px;"><strong style="font-size:15px;">Total transfer</strong><span class="row-mono" style="color:var(--accent);font-size:17px;font-weight:600;">{total_str}</span></div>
</div>
{right_card}
</div>"#
            )
        }
        "dokumen" => {
            if !has_any_lunas {
                r#"<div class="card"><h2 class="sec-title">Dokumen khusus peserta</h2><p class="muted">Dokumen dan pengumuman khusus peserta terbuka otomatis setelah pembayaran Anda disetujui (lunas).</p></div>"#.to_owned()
            } else {
                let doc_groups =
                    load_participant_documents_grouped(event.id, event.organization_id).await?;
                let mut doc_html = String::new();
                for (_gk, entries) in doc_groups {
                    if let Some(latest) = entries.first() {
                        let dt = escape_html(&latest.judul);
                        let sz = format_bytes(latest.size_bytes);
                        let ext = ext_for_mime(&latest.mime_type).to_ascii_uppercase();
                        doc_html.push_str(&format!(
                            r#"<div class="doc-item"><div><p class="doc-title">{dt}</p><p class="doc-sub">v{} &middot; {ext} &middot; {sz}</p></div><a href="/peserta/dokumen/{}" class="link-accent">Unduh</a></div>"#,
                            latest.versi, latest.id
                        ));
                    }
                }
                if doc_html.is_empty() {
                    doc_html = r#"<p class="muted">Belum ada dokumen khusus peserta.</p>"#.to_owned();
                }

                let anns = Announcement::query()
                    .filter(
                        Announcement::event_id.eq(event.id)
                            & Announcement::akses.eq("peserta")
                            & Announcement::diterbitkan_pada.is_not_null()
                            & Announcement::diarsipkan_pada.is_null(),
                    )
                    .order_by(Announcement::disematkan.desc())
                    .order_by(Announcement::diterbitkan_pada.desc())
                    .order_by(Announcement::id.desc())
                    .get()
                    .await?;
                let mut ann_html = String::new();
                for a in anns {
                    let at = escape_html(&a.judul);
                    let ab = escape_html(&a.isi);
                    let badge = if a.disematkan {
                        r#"<span class="badge-role badge-ketua" style="margin-right:8px;">Disematkan</span>"#
                    } else {
                        ""
                    };
                    ann_html.push_str(&format!(
                        r#"<div style="padding:16px 0;border-bottom:1px solid var(--line);"><h3 style="margin:0 0 6px;font-size:17px;font-weight:500;">{badge}{at}</h3><p style="margin:0;color:var(--muted);white-space:pre-wrap;">{ab}</p></div>"#
                    ));
                }
                if ann_html.is_empty() {
                    ann_html =
                        r#"<p class="muted">Belum ada pengumuman khusus peserta.</p>"#.to_owned();
                }

                format!(
                    r#"<div class="card">
<h2 class="sec-title">Dokumen khusus peserta</h2>
{doc_html}
</div>
<div class="card" style="margin-top:20px;">
<h2 class="sec-title">Pengumuman khusus peserta</h2>
{ann_html}
</div>"#
                )
            }
        }
        _ => {
            let wa_banner = if reg.status == "lunas" {
                category
                    .as_ref()
                    .and_then(|c| c.tautan_grup_wa.as_deref())
                    .filter(|u| validate_whatsapp_group_url(u))
                    .map(|url| {
                        let url_esc = escape_html(url);
                        format!(
                            r#"<div class="wa-banner"><div><p class="wa-title">Grup WhatsApp Resmi {cat_name}</p><p class="wa-sub">Terbuka otomatis setelah pembayaran disetujui.</p></div><a href="{url_esc}" target="_blank" rel="noopener noreferrer" class="btn-wa">Buka Grup WhatsApp</a></div>"#
                        )
                    })
                    .unwrap_or_default()
            } else {
                String::new()
            };

            let karya_section = match category.as_ref().and_then(|c| c.tenggat_karya) {
                None => String::new(),
                Some(tenggat) => {
                    let tenggat_str = format_wib_timestamp(tenggat);
                    let is_locked = now_ts > tenggat
                        || submission.as_ref().is_some_and(|s| s.dikunci_pada.is_some());
                    if reg.status != "lunas" {
                        format!(
                            r#"<section style="margin-bottom:28px;">
<div class="sec-head"><h2 class="sec-title">Pengumpulan Karya</h2><span class="deadline">Terkunci {tenggat_str}</span></div>
<div class="card"><p class="muted" style="margin:0;">Pengumpulan karya terbuka otomatis setelah pembayaran disetujui panitia (lunas).</p></div>
</section>"#
                        )
                    } else if is_locked {
                        let content = match submission {
                            Some(ref s) => {
                                let sj = escape_html(&s.judul);
                                let sd = s.deskripsi.as_deref().map(escape_html).unwrap_or_default();
                                let sl = s
                                    .tautan_eksternal
                                    .as_deref()
                                    .filter(|u| crate::actions::submissions::validate_external_url(u))
                                    .map(|u| {
                                        let ue = escape_html(u);
                                        format!(r#"<p style="margin:8px 0 0;"><a href="{ue}" target="_blank" rel="noopener noreferrer" class="link-accent">{ue}</a></p>"#)
                                    })
                                    .unwrap_or_default();
                                let sf = if s.berkas_path.as_deref().is_some_and(|p| !p.is_empty()) {
                                    let fnm = escape_html(s.berkas_nama_asli.as_deref().unwrap_or("karya"));
                                    let sz = format_bytes(s.berkas_ukuran.unwrap_or(0));
                                    format!(
                                        r#"<div class="file-box" style="margin-top:12px;"><div><div class="file-name">{fnm}</div><p class="file-meta">{sz} &middot; Tersimpan privat</p></div><a href="/peserta/karya/{}/berkas" class="link-accent">Unduh</a></div>"#,
                                        s.id
                                    )
                                } else {
                                    String::new()
                                };
                                format!(
                                    r#"<p style="margin:0;font-weight:600;font-size:16px;">{sj}</p>{}{}{sf}"#,
                                    if sd.is_empty() {
                                        String::new()
                                    } else {
                                        format!(r#"<p class="muted" style="margin:6px 0 0;">{sd}</p>"#)
                                    },
                                    sl
                                )
                            }
                            None => r#"<p class="muted" style="margin:0;">Tidak ada karya yang dikumpulkan sebelum tenggat berakhir.</p>"#.to_owned(),
                        };
                        format!(
                            r#"<section style="margin-bottom:28px;">
<div class="sec-head"><h2 class="sec-title">Pengumpulan Karya</h2><span class="badge-lock">Terkunci &middot; {tenggat_str}</span></div>
<div class="card">{content}</div>
</section>"#
                        )
                    } else {
                        let s_judul = submission
                            .as_ref()
                            .map(|s| escape_html(&s.judul))
                            .unwrap_or_default();
                        let s_url = submission
                            .as_ref()
                            .and_then(|s| s.tautan_eksternal.as_deref())
                            .map(escape_html)
                            .unwrap_or_default();
                        let s_desc = submission
                            .as_ref()
                            .and_then(|s| s.deskripsi.as_deref())
                            .map(escape_html)
                            .unwrap_or_default();
                        let existing_file = submission
                            .as_ref()
                            .filter(|s| s.berkas_path.as_deref().is_some_and(|p| !p.is_empty()))
                            .map(|s| {
                                let fnm = escape_html(s.berkas_nama_asli.as_deref().unwrap_or("karya"));
                                let sz = format_bytes(s.berkas_ukuran.unwrap_or(0));
                                format!(
                                    r#"<div class="file-box"><div><div class="file-name">{fnm}</div><p class="file-meta">{sz} &middot; Tersimpan privat</p></div><a href="/peserta/karya/{}/berkas" class="link-accent">Unduh</a></div>"#,
                                    s.id
                                )
                            })
                            .unwrap_or_default();
                        format!(
                            r#"<section style="margin-bottom:28px;">
<div class="sec-head"><h2 class="sec-title">Pengumpulan Karya</h2><span class="deadline">Terkunci {tenggat_str}</span></div>
<form method="post" action="/peserta/karya" enctype="multipart/form-data">
<input type="hidden" name="_token" value="{csrf_esc}">
<input type="hidden" name="registration_id" value="{rid}">
<div class="field"><label for="k-judul">Judul karya</label><input id="k-judul" name="judul" type="text" required maxlength="200" value="{s_judul}" placeholder="Judul karya atau proyek tim" class="input"></div>
<div class="field"><label for="k-url">Tautan repositori / demo (opsional jika unggah berkas)</label><input id="k-url" name="tautan_eksternal" type="url" maxlength="512" value="{s_url}" placeholder="https://github.com/tim/proyek" class="input"></div>
<div class="field"><label for="k-desc">Catatan singkat (opsional)</label><textarea id="k-desc" name="deskripsi" rows="2" maxlength="2000" class="input textarea">{s_desc}</textarea></div>
{existing_file}
<div class="field"><label for="k-file">Unggah / ganti berkas karya (PDF, ZIP, PNG, JPG, WebP, maks. 10 MB)</label><input id="k-file" name="berkas" type="file" accept=".pdf,.zip,.png,.jpg,.jpeg,.webp" class="file-input"></div>
<button type="submit" class="btn-white">Simpan Karya</button>
</form>
</section>"#,
                            rid = reg.id
                        )
                    }
                }
            };

            let summary_list = if team.is_some() {
                let mut rows = String::new();
                for m in &members {
                    let mn = escape_html(&m.nama);
                    let rp = if m.peran == "ketua" { "Ketua" } else { "Anggota" };
                    rows.push_str(&format!(
                        r#"<div class="row"><span><strong>{mn}</strong> <span class="muted">({rp})</span></span><span class="row-mono">{}</span></div>"#,
                        escape_html(&m.email)
                    ));
                }
                rows
            } else {
                format!(
                    r#"<div class="row"><span class="row-label">Peserta</span><span class="row-mono">{}</span></div>
<div class="row"><span class="row-label">Email</span><span class="row-mono">{}</span></div>"#,
                    escape_html(&reg.nama),
                    escape_html(&reg.email)
                )
            };

            let total_str = format_rupiah(reg.harga_saat_daftar + reg.kode_unik);
            let pay_note = format!("Pembayaran: {total_str}");

            let right_card = format!(
                r#"<aside class="card">
<p class="muted" style="margin:0 0 8px;text-align:center;">Ringkasan Pendaftaran</p>
<h2 class="sec-title" style="text-align:center;font-size:26px;">{}</h2>
<p class="muted" style="margin:0 0 18px;text-align:center;">{cat_name}</p>
<div class="row"><span class="row-label">No. pendaftaran</span><span class="row-mono" style="color:var(--accent);">{nomor_esc}</span></div>
<div class="row"><span class="row-label">Jadwal</span><span class="row-mono">{jadwal_esc}</span></div>
<div class="row"><span class="row-label">Lokasi</span><span class="row-mono">{lokasi_esc}</span></div>
<div style="margin-top:18px;display:grid;gap:10px;">
<a href="/peserta?tab=pembayaran{reg_q}" class="btn-white">Lihat Pembayaran</a>
<a href="/peserta?tab=dokumen{reg_q}" class="btn-ghost">Dokumen Khusus</a>
</div>
</aside>"#,
                escape_html(&reg.nama)
            );

            format!(
                r#"{wa_banner}
<div class="grid-main">
<div>
{karya_section}
<section class="{divider_cls}">
<h2 class="sec-title">{summary_heading}</h2>
{summary_list}
<p class="muted" style="margin-top:14px;font-family:var(--font-mono);font-size:12px;">{pay_note}</p>
</section>
</div>
{right_card}
</div>"#,
                divider_cls = if karya_section.is_empty() {
                    ""
                } else {
                    "divider-top"
                },
                summary_heading = if team.is_some() {
                    "Anggota Tim &amp; Pembayaran"
                } else {
                    "Data Peserta &amp; Pembayaran"
                }
            )
        }
    };

    let html = render_peserta_shell(
        &event,
        &organizer_raw,
        logo_tok.as_deref(),
        heading_raw,
        &reg.status,
        &meta_line,
        &switcher_html,
        &tabs_html,
        flash_html,
        &body_html,
    );
    Ok(no_store_html(html, StatusCode::OK))
}

pub async fn submit_karya(
    session: Session,
    Params(subdomain): Params<String>,
    Valid(form): Valid<SubmissionForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Err(laravel::abort(401));
    };
    if phase == EventPhase::Archived {
        return Ok(render_peserta_error_html(
            "Event telah selesai dan tidak lagi menerima karya.",
            "/peserta",
            StatusCode::CONFLICT,
        ));
    }
    let regs = load_participant_registrations(event.id, participant.id).await?;
    let Some(reg) = pick_active_registration(&regs, form.registration_id) else {
        return Err(laravel::abort(404));
    };
    if let Some(req_id) = form.registration_id
        && req_id != reg.id
    {
        return Err(laravel::abort(404));
    }

    let file_upload = if let Some(up) = form.berkas {
        if up.size() == 0 {
            None
        } else {
            let bytes = up
                .bytes()
                .await
                .map_err(|e| laravel::Error::msg(format!("failed to read submission: {e}")))?;
            Some(SubmissionFileUpload {
                original_name: up.client_name().to_owned(),
                bytes,
            })
        }
    } else {
        None
    };

    let back_href = format!("/peserta?tab=karya&reg={}", reg.id);
    match upsert_submission_for_participant(UpsertSubmissionInput {
        event_id: event.id,
        participant_id: participant.id,
        registration_id: reg.id,
        judul: form.judul,
        deskripsi: form.deskripsi,
        tautan_eksternal: form.tautan_eksternal,
        file: file_upload,
    })
    .await
    {
        Ok(_) => Ok(redirect_see_other(&format!(
            "/peserta?tab=karya&reg={}&karya=tersimpan",
            reg.id
        ))),
        Err(SubmissionError::NotFound) => Err(laravel::abort(404)),
        Err(SubmissionError::Forbidden(msg)) => {
            Ok(render_peserta_error_html(&msg, &back_href, StatusCode::FORBIDDEN))
        }
        Err(SubmissionError::Conflict(msg)) => {
            Ok(render_peserta_error_html(&msg, &back_href, StatusCode::CONFLICT))
        }
        Err(SubmissionError::Validation(_, msg)) => Ok(render_peserta_error_html(
            &msg,
            &back_href,
            StatusCode::UNPROCESSABLE_ENTITY,
        )),
        Err(SubmissionError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn download_karya(
    session: Session,
    Params((subdomain, submission_id)): Params<(String, u64)>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" || phase == EventPhase::Archived {
        return Err(laravel::abort(404));
    }
    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Err(laravel::abort(403));
    };
    let sub = Submission::first_where(
        Submission::id.eq(submission_id) & Submission::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;

    let _owned_reg = Registration::first_where(
        Registration::id.eq(sub.registration_id)
            & Registration::event_id.eq(event.id)
            & Registration::participant_id.eq(Some(participant.id)),
    )
    .await?
    .or_abort(404)?;

    let path = sub.berkas_path.or_abort(404)?;
    let mime = sub
        .berkas_mime
        .unwrap_or_else(|| "application/octet-stream".to_owned());
    let orig = sub.berkas_nama_asli.unwrap_or_else(|| "karya".to_owned());
    let bytes = match storage::get(&path).await {
        Ok(b) => b,
        Err(_) => return Err(laravel::abort(404)),
    };
    let stem = sanitize_file_stem(&orig);
    let ext = ext_for_mime(&mime);
    let filename = format!("{stem}.{ext}");

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, mime)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer"))
}

pub async fn upload_proof(
    session: Session,
    Params(subdomain): Params<String>,
    Valid(form): Valid<PesertaProofForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Err(laravel::abort(401));
    };
    if phase == EventPhase::Archived {
        return Ok(render_peserta_error_html(
            "Event telah selesai dan tidak lagi menerima bukti pembayaran.",
            "/peserta",
            StatusCode::CONFLICT,
        ));
    }
    let regs = load_participant_registrations(event.id, participant.id).await?;
    let Some(reg) = pick_active_registration(&regs, form.registration_id) else {
        return Err(laravel::abort(404));
    };
    if let Some(req_id) = form.registration_id
        && req_id != reg.id
    {
        return Err(laravel::abort(404));
    }
    let back_href = format!("/peserta?tab=pembayaran&reg={}", reg.id);
    let Some(tok) = reg.status_token.as_deref() else {
        return Ok(render_peserta_error_html(
            "Tautan pembayaran belum tersedia untuk pendaftaran ini.",
            &back_href,
            StatusCode::CONFLICT,
        ));
    };
    let Some(file) = form.bukti_transfer else {
        return Ok(render_peserta_error_html(
            "Berkas bukti transfer wajib dipilih.",
            &back_href,
            StatusCode::UNPROCESSABLE_ENTITY,
        ));
    };
    let bytes = file
        .bytes()
        .await
        .map_err(|e| laravel::Error::msg(format!("failed to read proof upload: {e}")))?;
    let metode = form.metode.as_deref().unwrap_or("transfer_bank");

    match submit_payment_proof_by_token(event.id, tok, metode, &bytes).await {
        Ok(_) => Ok(redirect_see_other(&format!(
            "/peserta?tab=pembayaran&reg={}&bukti=terkirim",
            reg.id
        ))),
        Err(PaymentActionError::NotFound) => Err(laravel::abort(404)),
        Err(PaymentActionError::Conflict(msg)) => {
            Ok(render_peserta_error_html(&msg, &back_href, StatusCode::CONFLICT))
        }
        Err(PaymentActionError::Validation(_, msg)) => Ok(render_peserta_error_html(
            &msg,
            &back_href,
            StatusCode::UNPROCESSABLE_ENTITY,
        )),
        Err(PaymentActionError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn qris(
    session: Session,
    Params(subdomain): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" || phase == EventPhase::Archived {
        return Err(laravel::abort(404));
    }
    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Err(laravel::abort(403));
    };
    let regs = load_participant_registrations(event.id, participant.id).await?;
    let requested_reg = query_param(&request, "reg").and_then(|v| v.parse::<u64>().ok());
    let reg = pick_active_registration(&regs, requested_reg).or_abort(404)?;
    if let Some(req_id) = requested_reg
        && req_id != reg.id
    {
        return Err(laravel::abort(404));
    }

    let qris_id = event.qris_media_id.or_abort(404)?;
    let media = MediaFile::first_where(
        MediaFile::id.eq(qris_id) & MediaFile::organization_id.eq(event.organization_id),
    )
    .await?
    .or_abort(404)?;
    let bytes = match storage::get(&media.path).await {
        Ok(b) => b,
        Err(_) => return Err(laravel::abort(404)),
    };

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(header::CACHE_CONTROL, "private, max-age=300"))
}

pub async fn download_proof(
    session: Session,
    Params((subdomain, payment_id)): Params<(String, u64)>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" || phase == EventPhase::Archived {
        return Err(laravel::abort(404));
    }
    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Err(laravel::abort(403));
    };
    let pay = Payment::find(payment_id).await?.or_abort(404)?;
    let _owned_reg = Registration::first_where(
        Registration::id.eq(pay.registration_id)
            & Registration::event_id.eq(event.id)
            & Registration::participant_id.eq(Some(participant.id)),
    )
    .await?
    .or_abort(404)?;
    if pay.berkas_bukti.trim().is_empty() {
        return Err(laravel::abort(404));
    }
    let bytes = match storage::get(&pay.berkas_bukti).await {
        Ok(b) => b,
        Err(_) => return Err(laravel::abort(404)),
    };
    let ext = ext_for_mime(&pay.mime_type);
    let filename = format!("bukti-{}.{ext}", pay.id);

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, pay.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer"))
}

pub async fn download_document(
    session: Session,
    Params((subdomain, doc_id)): Params<(String, u64)>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" || phase == EventPhase::Archived {
        return Err(laravel::abort(404));
    }
    let Some(participant) = current_portal_participant(&session, event.id).await? else {
        return Err(laravel::abort(403));
    };
    let has_lunas = Registration::first_where(
        Registration::event_id.eq(event.id)
            & Registration::participant_id.eq(Some(participant.id))
            & Registration::status.eq("lunas"),
    )
    .await?
    .is_some();
    if !has_lunas {
        return Err(laravel::abort(403));
    }

    let (doc, media) =
        find_participant_document_for_download(event.id, event.organization_id, doc_id)
            .await?
            .or_abort(404)?;
    let bytes = match storage::get(&media.path).await {
        Ok(b) => b,
        Err(_) => return Err(laravel::abort(404)),
    };
    let ext = ext_for_mime(&media.mime_type);
    let stem = sanitize_file_stem(&doc.judul);
    let filename = format!("{stem}-v{}.{ext}", doc.versi);

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, media.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer"))
}
