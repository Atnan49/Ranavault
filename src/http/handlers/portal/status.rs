use laravel::http::{Response, StatusCode, UploadedFile, header};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::storage;

use super::participant_auth::{ParticipantResetForm, login_portal_participant};
use super::{escape_html, format_rupiah, load_branding_and_tokens, resolve_portal_event};
use crate::actions::categories::validate_whatsapp_group_url;
use crate::actions::events::EventPhase;
use crate::actions::participant_auth::{ParticipantAuthError, activate_by_status_token};
use crate::actions::payments::{PaymentActionError, submit_payment_proof_by_token};
use crate::actions::registrations::format_wib_timestamp;
use crate::models::{Category, MediaFile, Participant, Payment, Registration, Team};

#[laravel::input]
#[validate(anyone)]
pub struct ProofUploadForm {
    pub metode: Option<String>,
    pub bukti_transfer: Option<UploadedFile>,
}

fn status_badge_style(status: &str) -> (&'static str, &'static str, &'static str) {
    match status {
        "menunggu_bayar" => ("Menunggu pembayaran", "#FBE180", "#0C0C0F"),
        "menunggu_verifikasi" => ("Menunggu verifikasi", "#FBE180", "#0C0C0F"),
        "lunas" => ("Lunas", "#A6E8CD", "#0C0C0F"),
        "ditolak" => ("Ditolak", "#FCA5A5", "#0C0C0F"),
        "kedaluwarsa" => ("Kedaluwarsa", "#DAC6F9", "#0C0C0F"),
        "dibatalkan" => ("Dibatalkan", "#DAC6F9", "#0C0C0F"),
        _ => ("Tercatat", "#DAC6F9", "#0C0C0F"),
    }
}

pub async fn show(
    _session: Session,
    Params((subdomain, status_token)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    let tok = status_token.trim();
    if tok.is_empty() {
        return Err(laravel::abort(404));
    }

    let reg = Registration::first_where(
        Registration::event_id.eq(event.id) & Registration::status_token.eq(Some(tok.to_owned())),
    )
    .await?
    .or_abort(404)?;

    let (_template_slug, organizer_raw, _accent, _font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
    let category = Category::find(reg.category_id).await?;
    let team = Team::first_where(Team::registration_id.eq(reg.id)).await?;
    let latest_payment = Payment::query()
        .filter(Payment::registration_id.eq(reg.id))
        .order_by(Payment::id.desc())
        .first()
        .await?;

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let title = escape_html(&event.judul);
    let organizer = escape_html(&organizer_raw);
    let tok_esc = escape_html(tok);
    let display_name = team
        .as_ref()
        .map(|t| escape_html(&t.nama_tim))
        .unwrap_or_else(|| escape_html(&reg.nama));
    let nomor_display = reg
        .nomor_pendaftaran
        .as_deref()
        .map(escape_html)
        .unwrap_or_else(|| format!("#{}", reg.id));
    let cat_name = category
        .as_ref()
        .map(|c| escape_html(&c.nama))
        .unwrap_or_else(|| "-".to_owned());
    let cat_slug = category
        .as_ref()
        .and_then(|c| c.slug.as_deref())
        .map(escape_html)
        .unwrap_or_default();
    let jadwal_esc = event
        .jadwal_teks
        .as_deref()
        .map(escape_html)
        .unwrap_or_else(|| "-".to_owned());
    let lokasi_esc = event
        .lokasi
        .as_deref()
        .map(escape_html)
        .unwrap_or_else(|| "-".to_owned());

    let logo_html = logo_tok
        .as_deref()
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
            format!(r#"<span class="brand-mark" aria-hidden="true">{}</span>"#, escape_html(&initial))
        });

    let (badge_label, badge_bg, badge_fg) = status_badge_style(&reg.status);
    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
    let is_past_deadline = laravel::now().timestamp() >= reg.kedaluwarsa_pada;
    let is_archived = phase == EventPhase::Archived;
    let nomor_raw = reg
        .nomor_pendaftaran
        .as_deref()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("#{}", reg.id));
    let host_label = escape_html(&format!("{}.{portal_base}/status/{nomor_raw}", event.subdomain));
    let total_amount = reg.harga_saat_daftar + reg.kode_unik;
    let total_str = format_rupiah(total_amount);
    let deadline_str = format_wib_timestamp(reg.kedaluwarsa_pada);

    let flash_ok = request
        .uri()
        .query()
        .is_some_and(|q| q.contains("terkirim=1"));
    let flash_html = if flash_ok {
        r#"<div class="flash-ok" role="status">Bukti transfer diterima. Panitia akan memverifikasi pembayaran Anda.</div>"#
    } else {
        ""
    };

    let wa_banner_html = if reg.status == "lunas" {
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

    let can_activate = if event.mode_akses_peserta == "dengan_akun" && !is_archived {
        match reg.participant_id {
            Some(pid) => Participant::first_where(
                Participant::id.eq(pid) & Participant::event_id.eq(event.id),
            )
            .await?
            .is_some_and(|p| p.password_hash.is_none()),
            None => false,
        }
    } else {
        false
    };
    let activate_card_html = if can_activate {
        format!(
            r#"<section class="card activate-card">
<h2 class="card-title">Aktifkan akun peserta Anda</h2>
<p class="hint" style="margin-top:0;margin-bottom:14px;">Buat kata sandi agar Anda dapat masuk ke dashboard peserta di /peserta untuk memantau tim, dokumen khusus, dan mengumpulkan karya.</p>
<form method="post" action="/status/{tok_esc}/aktifkan-akun" class="upload-form" style="margin-top:0;">
<input type="hidden" name="_token" value="{csrf_esc}">
<label for="act-pw" class="label">Kata sandi</label>
<input id="act-pw" type="password" name="password" required minlength="8" autocomplete="new-password" placeholder="Kata sandi (minimal 8 karakter)" class="select" style="padding:10px 12px;">
<label for="act-pw2" class="label">Konfirmasi kata sandi</label>
<input id="act-pw2" type="password" name="password_confirmation" required minlength="8" autocomplete="new-password" placeholder="Konfirmasi kata sandi" class="select" style="padding:10px 12px;">
<button type="submit" class="btn-mint">Aktifkan &amp; Masuk Dashboard</button>
</form>
</section>"#
        )
    } else {
        String::new()
    };

    let main_block = match reg.status.as_str() {
        "menunggu_bayar" if is_archived => {
            r#"<h1>Event telah berakhir.</h1>
<p class="lead">Event ini sudah ditutup dan diarsipkan sehingga tidak lagi menerima bukti pembayaran.</p>"#
                .to_owned()
        }
        "menunggu_bayar" if is_past_deadline => format!(
            r#"<h1>Batas waktu pembayaran berakhir.</h1>
<p class="lead">Tenggat tahan kuota ({deadline_str}) telah berakhir sehingga pendaftaran ini tidak lagi menerima bukti pembayaran.</p>"#
        ),
        "menunggu_bayar" => {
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
            let rek_raw = event.rekening_nomor.as_deref().unwrap_or("-");
            let rek_esc = escape_html(rek_raw);
            let qris_html = if event.qris_media_id.is_some() {
                format!(
                    r#"<div class="qris-box"><p class="label">Atau pindai QRIS panitia</p><img src="/status/{tok_esc}/qris" alt="Kode QRIS pembayaran {title}" width="220" height="220" class="qris-img"></div>"#
                )
            } else {
                String::new()
            };
            let kode_note = if reg.kode_unik > 0 {
                format!("Nominal tepat, termasuk kode unik {:03}", reg.kode_unik)
            } else {
                "Nominal tepat".to_owned()
            };
            format!(
                r#"<h1>Selesaikan pembayaran Anda.</h1>
<p class="lead">Kursi ditahan sampai {deadline_str}. Setelah itu kuota dilepas otomatis.</p>
<div class="card">
<h2 class="card-title">Transfer ke rekening panitia</h2>
<div class="copy-row">
<div>
<p class="label">{bank_line}</p>
<p class="mono-lg" id="val-rek">{rek_esc}</p>
</div>
<button type="button" class="btn-copy" onclick="copyText('val-rek', this)">Salin</button>
</div>
<div class="divider"></div>
<div class="copy-row">
<div>
<p class="label">{kode_note}</p>
<p class="mono-amount" id="val-amt">{total_str}</p>
</div>
<button type="button" class="btn-copy" onclick="copyText('val-amt', this)">Salin</button>
</div>
{qris_html}
</div>
<form method="post" action="/status/{tok_esc}/unggah-bukti" enctype="multipart/form-data" class="upload-form">
<input type="hidden" name="_token" value="{csrf_esc}">
<div class="field-inline">
<label for="metode" class="label">Metode pembayaran</label>
<select id="metode" name="metode" class="select">
<option value="transfer_bank">Transfer Bank</option>
<option value="qris">QRIS</option>
</select>
</div>
<label for="bukti_transfer" class="dropzone">
<strong>Unggah bukti transfer</strong>
<span>JPG, PNG, WebP, atau PDF, maks. 5 MB. Hanya bisa dilihat panitia.</span>
<input id="bukti_transfer" name="bukti_transfer" type="file" required accept=".pdf,.png,.jpg,.jpeg,.webp,application/pdf,image/png,image/jpeg,image/webp" class="file-input" onchange="showFile(this)">
<span id="file-picked" class="file-picked"></span>
</label>
<button type="submit" class="btn-mint">Kirim Bukti Transfer</button>
</form>"#
            )
        }
        "menunggu_verifikasi" => format!(
            r#"<h1>Bukti transfer sedang diperiksa.</h1>
<p class="lead">Panitia telah menerima bukti pembayaran sebesar {total_str}. Kuota Anda tetap aman selama proses verifikasi.</p>
<div class="card">
<p class="label">Nomor pendaftaran</p>
<p class="mono-lg">{nomor_display}</p>
<p class="hint">Anda akan menerima email begitu pembayaran disetujui atau jika panitia memerlukan perbaikan.</p>
</div>"#
        ),
        "lunas" => {
            let lunas_hint = if event.mode_akses_peserta == "dengan_akun" {
                r#"Pantau tim, dokumen khusus, dan karya Anda di <a href="/peserta" style="color:#DAC6F9;font-weight:600;">Dashboard Peserta (/peserta)</a>. Tiket QR akan tersedia pada pembaruan berikutnya."#
            } else {
                "Tiket QR akan tersedia pada pembaruan berikutnya."
            };
            format!(
                r#"<h1>Pendaftaran Anda sudah lunas.</h1>
<p class="lead">Terima kasih, pembayaran untuk {title} telah diverifikasi oleh panitia.</p>
<div class="card">
<p class="label">Nomor pendaftaran</p>
<p class="mono-lg">{nomor_display}</p>
<p class="hint">{lunas_hint}</p>
</div>"#
            )
        }
        "ditolak" => {
            let reason = latest_payment
                .as_ref()
                .and_then(|p| p.alasan_tolak.as_deref())
                .map(escape_html)
                .unwrap_or_else(|| "Bukti pembayaran belum sesuai ketentuan panitia.".to_owned());
            let retry_btn = if !cat_slug.is_empty() {
                format!(r#"<a href="/kategori/{cat_slug}/daftar" class="btn-mint">Daftar ulang</a>"#)
            } else {
                String::new()
            };
            format!(
                r#"<h1>Pembayaran perlu diperiksa ulang.</h1>
<p class="lead">Bukti pembayaran Anda ditolak oleh panitia dan kuota telah dilepas kembali.</p>
<div class="card card-danger">
<p class="label" style="color:#FCA5A5;">Alasan penolakan</p>
<p style="margin:6px 0 0;">{reason}</p>
</div>
<div style="margin-top:20px;">{retry_btn}</div>"#
            )
        }
        _ => format!(
            r#"<h1>Pendaftaran tidak lagi aktif.</h1>
<p class="lead">Status pendaftaran ini adalah <strong>{badge_label}</strong> dan kuota telah dilepas kembali.</p>"#
        ),
    };

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<meta name="referrer" content="no-referrer">
<title>Status {nomor_display} | {title}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap" rel="stylesheet">
<style>
:root {{
  --bg: #090A0C; --surface: #131417; --line: #1E2024; --line-soft: #262830;
  --ink: #FEFFFF; --muted: #AFB0B2; --mint: #A6E8CD; --accent: #DAC6F9;
  --font-serif: 'Instrument Serif', Georgia, serif;
  --font-sans: 'Inter', system-ui, -apple-system, sans-serif;
  --font-mono: 'JetBrains Mono', ui-monospace, monospace;
}}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; background: var(--bg); color: var(--ink); font-family: var(--font-sans); line-height: 1.55; overflow-x: hidden; }}
a[href], button:not(:disabled), label {{ cursor: pointer; }}
:focus-visible {{ outline: 2px solid var(--mint); outline-offset: 2px; }}
.topbar {{ border-bottom: 1px solid var(--line); }}
.topbar-in {{ max-width: 1120px; margin: 0 auto; padding: 14px 20px; display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
.brand-link {{ display: inline-flex; align-items: center; gap: 10px; color: var(--ink); text-decoration: none; min-height: 44px; min-width: 0; }}
.brand-logo {{ width: 28px; height: 28px; border-radius: 6px; object-fit: cover; flex-shrink: 0; }}
.brand-mark {{ width: 28px; height: 28px; border-radius: 6px; background: var(--mint); color: #0C0C0F; font-weight: 600; display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }}
.brand-title {{ font-weight: 600; font-size: 15px; }}
.brand-host {{ font-family: var(--font-mono); font-size: 12px; color: var(--muted); overflow-wrap: anywhere; }}
.back-link {{ display: inline-flex; align-items: center; min-height: 44px; color: var(--mint); text-decoration: none; font-size: 14px; font-weight: 500; }}
.wrap {{ max-width: 1120px; margin: 0 auto; padding: 40px 20px 64px; display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 40px; align-items: start; }}
.pill {{ display: inline-block; padding: 6px 14px; border-radius: 999px; font-size: 13px; font-weight: 600; background: {badge_bg}; color: {badge_fg}; margin-bottom: 16px; }}
h1 {{ font-family: var(--font-serif); font-size: clamp(34px, 4.5vw, 52px); line-height: 1.08; font-weight: 400; margin: 0 0 12px; letter-spacing: -0.01em; }}
.lead {{ color: var(--muted); font-size: 15px; margin: 0 0 24px; max-width: 60ch; }}
.card {{ background: var(--surface); border: 1px solid var(--line); border-radius: 12px; padding: 22px; }}
.card-danger {{ border-color: #6E252C; background: #2A1215; }}
.card-title {{ font-family: var(--font-serif); font-size: 24px; font-weight: 400; margin: 0 0 16px; }}
.copy-row {{ display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }}
.label {{ font-size: 13px; color: var(--muted); margin: 0 0 4px; }}
.mono-lg {{ font-family: var(--font-mono); font-size: 22px; font-weight: 500; margin: 0; letter-spacing: 0.02em; overflow-wrap: anywhere; }}
.mono-amount {{ font-family: var(--font-mono); font-size: 28px; font-weight: 600; margin: 0; color: var(--mint); }}
.divider {{ height: 1px; background: var(--line); margin: 18px 0; }}
.btn-copy {{ min-height: 44px; padding: 0 18px; border-radius: 8px; border: 1px solid var(--line-soft); background: var(--bg); color: var(--ink); font-family: inherit; font-size: 14px; font-weight: 500; flex-shrink: 0; }}
.qris-box {{ margin-top: 20px; padding-top: 18px; border-top: 1px solid var(--line); }}
.qris-img {{ width: 220px; height: 220px; object-fit: contain; border-radius: 10px; background: #FFFFFF; padding: 8px; margin-top: 8px; }}
.upload-form {{ margin-top: 20px; display: grid; gap: 14px; }}
.field-inline {{ display: grid; gap: 6px; max-width: 240px; }}
.select {{ min-height: 44px; border-radius: 8px; border: 1px solid var(--line-soft); background: var(--surface); color: var(--ink); font-size: 16px; padding: 0 12px; }}
.dropzone {{ border: 1px dashed var(--line-soft); border-radius: 12px; padding: 24px 18px; text-align: center; background: var(--surface); display: grid; gap: 6px; justify-items: center; }}
.dropzone span {{ font-size: 13px; color: var(--muted); }}
.file-input {{ margin-top: 8px; color: var(--ink); font-size: 14px; max-width: 100%; }}
.file-picked {{ color: var(--mint) !important; font-weight: 500; }}
.btn-mint {{ display: inline-flex; align-items: center; justify-content: center; justify-self: start; min-height: 46px; padding: 0 24px; border-radius: 999px; border: none; background: var(--mint); color: #0C0C0F; font-family: inherit; font-size: 15px; font-weight: 600; text-decoration: none; }}
.flash-ok {{ border: 1px solid var(--mint); background: rgba(166,232,205,0.1); color: var(--mint); border-radius: 10px; padding: 12px 14px; margin-bottom: 18px; font-size: 14px; }}
.wa-banner {{ background: var(--accent); color: #0C0C0F; border-radius: 14px; padding: 18px 20px; margin: 18px 0 0; display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }}
.wa-title {{ font-family: var(--font-serif); font-size: 24px; line-height: 1.15; margin: 0; color: #0C0C0F; }}
.wa-sub {{ font-size: 13px; margin: 4px 0 0; color: #262133; }}
.btn-wa {{ display: inline-flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 18px; border-radius: 999px; background: #0C0C0F; color: #FEFFFF; text-decoration: none; font-size: 14px; font-weight: 600; flex-shrink: 0; }}
.activate-card {{ margin-top: 20px; }}
.detail-row {{ display: flex; justify-content: space-between; gap: 12px; padding: 9px 0; border-bottom: 1px solid var(--line); font-size: 14px; }}
.detail-row span {{ color: var(--muted); }}
.detail-row strong {{ text-align: right; color: var(--ink); overflow-wrap: anywhere; }}
.hint {{ font-size: 13px; color: var(--muted); margin: 14px 0 0; }}
.footer {{ border-top: 1px solid var(--line); }}
.footer-in {{ max-width: 1120px; margin: 0 auto; padding: 18px 20px; display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; font-size: 13px; color: var(--muted); }}
@media (max-width: 860px) {{
  .wrap {{ grid-template-columns: minmax(0, 1fr); gap: 24px; padding-top: 24px; }}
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
<a href="/" class="back-link">&larr; Beranda Event</a>
</div>
</header>

<main class="wrap">
<section>
{flash_html}
<span class="pill">{badge_label}</span>
{main_block}
{wa_banner_html}
{activate_card_html}
</section>

<aside>
<div class="card">
<h2 class="card-title">Detail pendaftaran</h2>
<div class="detail-row"><span>No. pendaftaran</span><strong style="font-family:var(--font-mono);">{nomor_display}</strong></div>
<div class="detail-row"><span>Nama / Tim</span><strong>{display_name}</strong></div>
<div class="detail-row"><span>Kategori</span><strong>{cat_name}</strong></div>
<div class="detail-row"><span>Waktu</span><strong>{jadwal_esc}</strong></div>
<div class="detail-row" style="border-bottom:none;"><span>Tempat</span><strong>{lokasi_esc}</strong></div>
</div>
<p class="hint">Simpan tautan halaman ini. Tautan yang sama juga dikirim ke email Anda.</p>
</aside>
</main>

<footer class="footer">
<div class="footer-in">
<span>{organizer} &middot; {title}</span>
<span>Dibuat dengan Ranavault</span>
</div>
</footer>

<script>
window.copyText = function(id, btn) {{
  var el = document.getElementById(id);
  if (!el || !navigator.clipboard) return;
  navigator.clipboard.writeText(el.textContent.trim()).then(function() {{
    var old = btn.textContent;
    btn.textContent = 'Disalin';
    setTimeout(function() {{ btn.textContent = old; }}, 1600);
  }});
}};
window.showFile = function(input) {{
  var out = document.getElementById('file-picked');
  if (!out || !input.files || !input.files[0]) return;
  var f = input.files[0];
  out.textContent = f.name + ' (' + Math.max(1, Math.round(f.size / 1024)) + ' KB)';
}};
</script>
</body>
</html>"##
    );

    Ok(Response::new(html)
        .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer"))
}

fn render_status_error_html(tok: &str, heading: &str, msg: &str, status: StatusCode) -> Response {
    let tok_esc = escape_html(tok);
    let heading_esc = escape_html(heading);
    let msg_esc = escape_html(msg);
    let html = format!(
        r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32"><meta name="referrer" content="no-referrer"><title>{heading_esc}</title><style>body{{margin:0;background:#090A0C;color:#FEFFFF;font-family:Inter,system-ui,sans-serif;display:grid;place-items:center;min-height:100dvh;padding:20px}}.card{{max-width:480px;background:#131417;border:1px solid #6E252C;border-radius:12px;padding:28px}}h1{{font-size:22px;margin:0 0 10px;color:#FCA5A5}}p{{color:#AFB0B2;line-height:1.5;margin:0 0 20px}}a{{display:inline-flex;align-items:center;min-height:44px;padding:0 20px;border-radius:999px;background:#FDFDFD;color:#0C0C0F;text-decoration:none;font-weight:600}}</style></head><body><main class="card"><h1>{heading_esc}</h1><p>{msg_esc}</p><a href="/status/{tok_esc}">Kembali ke halaman status</a></main></body></html>"#
    );
    Response::new(html)
        .with_status(status)
        .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .with_header(header::CACHE_CONTROL, "private, no-store")
        .with_header(header::REFERRER_POLICY, "no-referrer")
}

fn render_proof_error_html(tok: &str, msg: &str, status: StatusCode) -> Response {
    render_status_error_html(tok, "Gagal mengunggah bukti", msg, status)
}

pub async fn upload_proof(
    Params((subdomain, status_token)): Params<(String, String)>,
    Valid(form): Valid<ProofUploadForm>,
) -> laravel::Result<Response> {
    let (event, _phase) = resolve_portal_event(&subdomain).await?;
    let tok = status_token.trim();
    let Some(file) = form.bukti_transfer else {
        return Ok(render_proof_error_html(
            tok,
            "Berkas bukti transfer wajib dipilih.",
            StatusCode::UNPROCESSABLE_ENTITY,
        ));
    };
    let bytes = file
        .bytes()
        .await
        .map_err(|e| laravel::Error::msg(format!("failed to read proof upload: {e}")))?;
    let metode = form.metode.as_deref().unwrap_or("transfer_bank");

    match submit_payment_proof_by_token(event.id, tok, metode, &bytes).await {
        Ok(_) => Ok(Response::new("")
            .with_status(StatusCode::SEE_OTHER)
            .with_header(header::LOCATION, format!("/status/{tok}?terkirim=1"))
            .with_header(header::CACHE_CONTROL, "private, no-store")
            .with_header(header::REFERRER_POLICY, "no-referrer")),
        Err(PaymentActionError::NotFound) => Err(laravel::abort(404)),
        Err(PaymentActionError::Conflict(msg)) => {
            Ok(render_proof_error_html(tok, &msg, StatusCode::CONFLICT))
        }
        Err(PaymentActionError::Validation(_, msg)) => Ok(render_proof_error_html(
            tok,
            &msg,
            StatusCode::UNPROCESSABLE_ENTITY,
        )),
        Err(PaymentActionError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn qris(
    Params((subdomain, status_token)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let (event, _phase) = resolve_portal_event(&subdomain).await?;
    let tok = status_token.trim();
    let _reg = Registration::first_where(
        Registration::event_id.eq(event.id) & Registration::status_token.eq(Some(tok.to_owned())),
    )
    .await?
    .or_abort(404)?;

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

pub async fn activate_account(
    session: Session,
    Params((subdomain, status_token)): Params<(String, String)>,
    Valid(form): Valid<ParticipantResetForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    if phase == EventPhase::Archived {
        return Ok(render_status_error_html(
            status_token.trim(),
            "Gagal mengaktifkan akun",
            "Event telah selesai dan diarsipkan.",
            StatusCode::CONFLICT,
        ));
    }
    let tok = status_token.trim();
    match activate_by_status_token(event.id, tok, &form.password, &form.password_confirmation).await {
        Ok(participant) => {
            login_portal_participant(&session, &participant)?;
            Ok(Response::new("")
                .with_status(StatusCode::SEE_OTHER)
                .with_header(header::LOCATION, "/peserta")
                .with_header(header::CACHE_CONTROL, "private, no-store")
                .with_header(header::REFERRER_POLICY, "no-referrer"))
        }
        Err(ParticipantAuthError::NotFound) => Err(laravel::abort(404)),
        Err(ParticipantAuthError::Conflict(msg)) => Ok(render_status_error_html(
            tok,
            "Gagal mengaktifkan akun",
            &msg,
            StatusCode::CONFLICT,
        )),
        Err(ParticipantAuthError::Validation(_, msg)) => Ok(render_status_error_html(
            tok,
            "Gagal mengaktifkan akun",
            &msg,
            StatusCode::UNPROCESSABLE_ENTITY,
        )),
        Err(ParticipantAuthError::InvalidCredentials | ParticipantAuthError::InvalidToken) => {
            Err(laravel::abort(400))
        }
        Err(ParticipantAuthError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}
