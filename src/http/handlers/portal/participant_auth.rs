use laravel::http::{Response, StatusCode, header};
use laravel::prelude::*;
use laravel::session::Session;

use super::{escape_html, load_branding_and_tokens, render_archive_page, resolve_portal_event};
use crate::actions::events::EventPhase;
use crate::actions::participant_auth::{
    ParticipantAuthError, SignupOutcome, consume_token_and_set_password, hash_participant_token,
    login_participant, request_password_reset_or_activation, signup_participant,
};
use crate::models::{Event, Participant};

pub const SESSION_PARTICIPANT_ID: &str = "participant.id";
pub const SESSION_PARTICIPANT_EVENT_ID: &str = "participant.event_id";
pub const SESSION_PARTICIPANT_PW_FP: &str = "participant.pw_fp";

const HERO_MASUK: (&str, &str) = (
    "Masuk ke dashboard tim.",
    "Lengkapi berkas, unggah bukti bayar, pantau status verifikasi, dan kumpulkan karya di sini.",
);
const HERO_DAFTAR: (&str, &str) = (
    "Buat akun peserta.",
    "Daftar sekali untuk mengelola keikutsertaan, pembayaran, dokumen khusus, dan karya Anda.",
);
const HERO_FORGOT: (&str, &str) = (
    "Atur ulang kata sandi.",
    "Kami akan mengirimkan tautan aktivasi atau pemulihan kata sandi ke email pendaftaran Anda.",
);
const HERO_RESET: (&str, &str) = (
    "Tetapkan kata sandi baru.",
    "Gunakan kata sandi baru minimal 8 karakter untuk langsung masuk ke dashboard peserta.",
);
const HERO_TANPA_AKUN: (&str, &str) = (
    "Pendaftaran tanpa akun.",
    "Event ini menggunakan tautan status yang dikirim ke email Anda.",
);

fn password_fingerprint(hash: Option<&str>) -> Option<String> {
    hash.filter(|h| !h.is_empty()).map(hash_participant_token)
}

fn forget_portal_participant(session: &Session) {
    session.forget(SESSION_PARTICIPANT_ID);
    session.forget(SESSION_PARTICIPANT_EVENT_ID);
    session.forget(SESSION_PARTICIPANT_PW_FP);
}

const NEUTRAL_NOTICE: &str =
    "Jika email tersebut terdaftar di event ini, kami telah mengirim tautan aktivasi atau informasi akun ke email Anda.";

#[laravel::input]
#[validate(anyone)]
pub struct ParticipantLoginForm {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub password: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ParticipantSignupForm {
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub email: String,
    pub whatsapp: Option<String>,
    pub asal_instansi: Option<String>,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub password_confirmation: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ParticipantForgotForm {
    #[serde(default)]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ParticipantResetForm {
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub password_confirmation: String,
}

pub async fn current_portal_participant(
    session: &Session,
    event_id: u64,
) -> laravel::Result<Option<Participant>> {
    let Some(pid) = session.get::<u64>(SESSION_PARTICIPANT_ID) else {
        return Ok(None);
    };
    let Some(sess_eid) = session.get::<u64>(SESSION_PARTICIPANT_EVENT_ID) else {
        forget_portal_participant(session);
        return Ok(None);
    };
    if sess_eid != event_id {
        forget_portal_participant(session);
        return Ok(None);
    }
    let found = Participant::first_where(
        Participant::id.eq(pid) & Participant::event_id.eq(event_id),
    )
    .await?;
    let Some(participant) = found else {
        forget_portal_participant(session);
        return Ok(None);
    };
    let expected_fp = password_fingerprint(participant.password_hash.as_deref());
    let session_fp = session
        .get::<String>(SESSION_PARTICIPANT_PW_FP)
        .filter(|s| !s.is_empty());
    if session_fp != expected_fp {
        forget_portal_participant(session);
        return Ok(None);
    }
    Ok(Some(participant))
}

pub fn login_portal_participant(session: &Session, participant: &Participant) -> laravel::Result<()> {
    session.regenerate()?;
    session.put(SESSION_PARTICIPANT_ID, participant.id);
    session.put(SESSION_PARTICIPANT_EVENT_ID, participant.event_id);
    session.put(
        SESSION_PARTICIPANT_PW_FP,
        password_fingerprint(participant.password_hash.as_deref()).unwrap_or_default(),
    );
    Ok(())
}

pub fn logout_portal_participant(session: &Session) -> laravel::Result<()> {
    session.invalidate()?;
    Ok(())
}

pub async fn participant_nav_link_html(
    session: &Session,
    event: &Event,
) -> laravel::Result<String> {
    if event.mode_akses_peserta != "dengan_akun" {
        return Ok(String::new());
    }
    let logged_in = current_portal_participant(session, event.id).await?.is_some();
    if logged_in {
        Ok(r#"<a href="/peserta" class="nav-link">Dashboard Peserta</a>"#.to_owned())
    } else {
        Ok(r#"<a href="/masuk" class="nav-link">Masuk Peserta</a>"#.to_owned())
    }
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

fn render_auth_shell(
    event: &Event,
    organizer_raw: &str,
    logo_tok: Option<&str>,
    path_label: &str,
    page_title: &str,
    hero_title: &str,
    hero_sub: &str,
    card_html: &str,
) -> String {
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let title = escape_html(&event.judul);
    let organizer = escape_html(organizer_raw);
    let sub = escape_html(&event.subdomain);
    let host_label = escape_html(&format!("{}.{portal_base}{path_label}", event.subdomain));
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
    let page_title_esc = escape_html(page_title);
    let hero_title_esc = escape_html(hero_title);
    let hero_sub_esc = escape_html(hero_sub);

    format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<meta name="referrer" content="no-referrer">
<title>{page_title_esc} | {title}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap" rel="stylesheet">
<style>
:root {{
  --bg: #090A0C; --surface: #131417; --line: #1E2024; --line-soft: #262830;
  --ink: #FEFFFF; --muted: #AFB0B2; --accent: #DAC6F9; --mint: #A6E8CD;
  --danger: #FCA5A5; --danger-bg: #2A1215;
  --font-serif: 'Instrument Serif', Georgia, serif;
  --font-sans: 'Inter', system-ui, -apple-system, sans-serif;
  --font-mono: 'JetBrains Mono', ui-monospace, monospace;
}}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; background: var(--bg); color: var(--ink); font-family: var(--font-sans); line-height: 1.55; min-height: 100dvh; display: flex; flex-direction: column; overflow-x: hidden; }}
a[href], button:not(:disabled) {{ cursor: pointer; }}
:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
.topbar {{ border-bottom: 1px solid var(--line); }}
.topbar-in {{ max-width: 1120px; margin: 0 auto; padding: 14px 20px; display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
.brand-link {{ display: inline-flex; align-items: center; gap: 10px; color: var(--ink); text-decoration: none; min-height: 44px; min-width: 0; }}
.brand-logo {{ width: 28px; height: 28px; border-radius: 6px; object-fit: cover; flex-shrink: 0; }}
.brand-mark {{ width: 28px; height: 28px; border-radius: 6px; background: var(--accent); color: #0C0C0F; font-weight: 600; display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }}
.brand-title {{ font-weight: 600; font-size: 15px; }}
.brand-host {{ font-family: var(--font-mono); font-size: 12px; color: var(--muted); overflow-wrap: anywhere; }}
.back-link {{ display: inline-flex; align-items: center; min-height: 44px; color: var(--accent); text-decoration: none; font-size: 14px; font-weight: 500; }}
.wrap {{ flex: 1; width: 100%; max-width: 1120px; margin: 0 auto; padding: 52px 20px; display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 400px); gap: 48px; align-items: center; }}
.hero-title {{ font-family: var(--font-serif); font-size: clamp(40px, 5.2vw, 60px); line-height: 1.06; font-weight: 400; margin: 0 0 14px; letter-spacing: -0.015em; }}
.hero-sub {{ color: var(--muted); font-size: 16px; margin: 0; max-width: 44ch; }}
.card {{ background: var(--surface); border: 1px solid var(--line); border-radius: 16px; padding: 28px; }}
.card-title {{ font-family: var(--font-serif); font-size: 30px; line-height: 1.15; font-weight: 400; margin: 0 0 18px; }}
.field {{ margin-bottom: 14px; }}
.field label {{ display: block; font-size: 13px; color: var(--muted); margin-bottom: 6px; font-weight: 500; }}
.input {{ width: 100%; min-height: 46px; border-radius: 10px; border: 1px solid var(--line-soft); background: var(--bg); color: var(--ink); font-family: inherit; font-size: 16px; padding: 10px 14px; }}
.input:hover {{ border-color: #464957; }}
.link-row {{ display: flex; justify-content: flex-end; margin: -4px 0 14px; }}
.link-accent {{ color: var(--accent); text-decoration: none; font-size: 13px; font-weight: 500; min-height: 44px; display: inline-flex; align-items: center; }}
.btn-primary {{ display: inline-flex; width: 100%; align-items: center; justify-content: center; min-height: 46px; padding: 0 22px; border-radius: 999px; border: none; background: #FDFDFD; color: #0C0C0F; font-family: inherit; font-size: 15px; font-weight: 600; text-decoration: none; }}
.btn-primary:hover {{ background: #E9E9EC; }}
.btn-ghost {{ display: inline-flex; width: 100%; align-items: center; justify-content: center; min-height: 46px; padding: 0 22px; border-radius: 999px; border: 1px solid var(--line-soft); background: transparent; color: var(--ink); font-family: inherit; font-size: 14px; font-weight: 500; text-decoration: none; }}
.btn-ghost:hover {{ border-color: #4A4E5A; }}
.divider {{ border-top: 1px solid var(--line); margin: 20px 0 16px; padding-top: 16px; }}
.muted-note {{ font-size: 12px; color: var(--muted); margin: 14px 0 0; }}
.alert-err {{ background: var(--danger-bg); border: 1px solid #6E252C; color: var(--danger); border-radius: 10px; padding: 11px 13px; font-size: 14px; margin-bottom: 16px; }}
.alert-ok {{ background: rgba(166, 232, 205, 0.1); border: 1px solid var(--mint); color: var(--mint); border-radius: 10px; padding: 11px 13px; font-size: 14px; margin-bottom: 16px; }}
.footer {{ border-top: 1px solid var(--line); }}
.footer-in {{ max-width: 1120px; margin: 0 auto; padding: 18px 20px; display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; font-size: 13px; color: var(--muted); }}
.footer-links {{ display: flex; gap: 18px; flex-wrap: wrap; }}
.footer a {{ color: var(--muted); text-decoration: none; display: inline-flex; align-items: center; min-height: 44px; }}
.footer a.report {{ color: var(--danger); }}
@media (max-width: 860px) {{
  .wrap {{ grid-template-columns: minmax(0, 1fr); gap: 28px; padding: 32px 20px; align-items: start; }}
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
<a href="/" class="back-link">&larr; Beranda Event</a>
</div>
</header>

<main class="wrap">
<section>
<h1 class="hero-title">{hero_title_esc}</h1>
<p class="hero-sub">{hero_sub_esc}</p>
</section>
<section class="card">
{card_html}
</section>
</main>

<footer class="footer">
<div class="footer-in">
<span>{organizer} &middot; {sub}.{portal_base}</span>
<div class="footer-links">
<a href="/#kategori">Kategori</a>
<a href="/dokumen">Dokumen</a>
<a href="/#lapor" class="report">Laporkan Event</a>
</div>
</div>
</footer>
</body>
</html>"##
    )
}

fn render_masuk_card(
    event_title: &str,
    tab: &str,
    email_val: &str,
    nama_val: &str,
    error: Option<&str>,
    notice: Option<&str>,
) -> String {
    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
    let title_esc = escape_html(event_title);
    let email_esc = escape_html(email_val);
    let nama_esc = escape_html(nama_val);
    let err_html = error
        .map(|m| format!(r#"<div class="alert-err" role="alert">{}</div>"#, escape_html(m)))
        .unwrap_or_default();
    let ok_html = notice
        .map(|m| format!(r#"<div class="alert-ok" role="status">{}</div>"#, escape_html(m)))
        .unwrap_or_default();

    if tab == "daftar" {
        format!(
            r#"<h2 class="card-title">Buat akun peserta</h2>
{err_html}{ok_html}
<form method="post" action="/daftar-akun">
<input type="hidden" name="_token" value="{csrf_esc}">
<div class="field"><label for="reg-nama">Nama lengkap</label><input id="reg-nama" name="nama" type="text" required maxlength="120" value="{nama_esc}" placeholder="Nama lengkap Anda" class="input"></div>
<div class="field"><label for="reg-email">Email</label><input id="reg-email" name="email" type="email" required maxlength="255" value="{email_esc}" placeholder="Email aktif" class="input"></div>
<div class="field"><label for="reg-pw">Kata sandi</label><input id="reg-pw" name="password" type="password" required minlength="8" autocomplete="new-password" placeholder="Minimal 8 karakter" class="input"></div>
<div class="field"><label for="reg-pw2">Konfirmasi kata sandi</label><input id="reg-pw2" name="password_confirmation" type="password" required minlength="8" autocomplete="new-password" placeholder="Ulangi kata sandi" class="input"></div>
<button type="submit" class="btn-primary">Buat Akun Peserta</button>
</form>
<div class="divider">
<p style="margin:0 0 10px;font-size:13px;font-weight:600;">Sudah punya akun?</p>
<a href="/masuk" class="btn-ghost">Masuk</a>
<p class="muted-note">Akun ini hanya berlaku di portal {title_esc}.</p>
</div>"#
        )
    } else {
        format!(
            r#"<h2 class="card-title">Masuk peserta</h2>
{err_html}{ok_html}
<form method="post" action="/masuk">
<input type="hidden" name="_token" value="{csrf_esc}">
<div class="field"><label for="login-email">Email</label><input id="login-email" name="email" type="email" required maxlength="255" value="{email_esc}" autocomplete="email" placeholder="Email yang dipakai mendaftar" class="input"></div>
<div class="field"><label for="login-pw">Kata sandi</label><input id="login-pw" name="password" type="password" required autocomplete="current-password" placeholder="Masukkan kata sandi" class="input"></div>
<div class="link-row"><a href="/lupa-sandi-peserta" class="link-accent">Lupa kata sandi?</a></div>
<button type="submit" class="btn-primary">Masuk</button>
</form>
<div class="divider">
<p style="margin:0 0 10px;font-size:13px;font-weight:600;">Belum punya akun?</p>
<a href="/masuk?tab=daftar" class="btn-ghost">Buat Akun Peserta</a>
<p class="muted-note">Akun ini hanya berlaku di portal {title_esc}.</p>
</div>"#
        )
    }
}

fn render_auth_conflict(
    event: &Event,
    organizer_raw: &str,
    logo_tok: Option<&str>,
    path_label: &str,
    msg: &str,
) -> Response {
    let msg_esc = escape_html(msg);
    let card = format!(
        r#"<h2 class="card-title">Akses ditutup</h2>
<div class="alert-err" role="alert">{msg_esc}</div>
<a href="/" class="btn-primary">Kembali ke Beranda Event</a>"#
    );
    no_store_html(
        render_auth_shell(
            event,
            organizer_raw,
            logo_tok,
            path_label,
            "Event diarsipkan",
            "Event telah berakhir.",
            "Portal ini sudah tidak menerima perubahan data atau pendaftaran baru.",
            &card,
        ),
        StatusCode::CONFLICT,
    )
}

fn render_tanpa_akun_info(event: &Event, organizer_raw: &str, logo_tok: Option<&str>) -> Response {
    let card = r#"<h2 class="card-title">Pendaftaran tanpa akun</h2>
<p style="margin:0 0 18px;font-size:14px;color:var(--muted);">Event ini menggunakan pendaftaran tanpa akun. Buka tautan status yang dikirim ke email Anda setelah mendaftar untuk mengunggah bukti pembayaran dan melihat grup WhatsApp.</p>
<a href="/" class="btn-primary">Kembali ke Beranda Event</a>"#;
    let html = render_auth_shell(
        event,
        organizer_raw,
        logo_tok,
        "/masuk",
        "Informasi akses peserta",
        HERO_TANPA_AKUN.0,
        HERO_TANPA_AKUN.1,
        card,
    );
    no_store_html(html, StatusCode::OK)
}

pub async fn show_masuk(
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
        return Ok(render_tanpa_akun_info(&event, &organizer_raw, logo_tok.as_deref()));
    }
    if current_portal_participant(&session, event.id).await?.is_some() {
        return Ok(redirect_see_other("/peserta"));
    }

    let tab = if request
        .uri()
        .query()
        .is_some_and(|q| q.contains("tab=daftar"))
    {
        "daftar"
    } else {
        "masuk"
    };
    let card = render_masuk_card(&event.judul, tab, "", "", None, None);
    let (hero_title, hero_sub) = if tab == "daftar" { HERO_DAFTAR } else { HERO_MASUK };
    Ok(no_store_html(
        render_auth_shell(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/masuk",
            if tab == "daftar" { "Buat akun peserta" } else { "Masuk peserta" },
            hero_title,
            hero_sub,
            &card,
        ),
        StatusCode::OK,
    ))
}

pub async fn login(
    session: Session,
    Params(subdomain): Params<String>,
    Valid(form): Valid<ParticipantLoginForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    let (_tpl, organizer_raw, _accent, _font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
    if phase == EventPhase::Archived {
        return Ok(render_auth_conflict(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/masuk",
            "Event telah selesai dan diarsipkan.",
        ));
    }

    match login_participant(event.id, &form.email, &form.password).await {
        Ok(participant) => {
            login_portal_participant(&session, &participant)?;
            Ok(redirect_see_other("/peserta"))
        }
        Err(ParticipantAuthError::InvalidCredentials) => {
            let card = render_masuk_card(
                &event.judul,
                "masuk",
                &form.email,
                "",
                Some("Email atau kata sandi tidak cocok."),
                None,
            );
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/masuk",
                    "Masuk peserta",
                    HERO_MASUK.0,
                    HERO_MASUK.1,
                    &card,
                ),
                StatusCode::UNPROCESSABLE_ENTITY,
            ))
        }
        Err(ParticipantAuthError::NotFound) => Err(laravel::abort(404)),
        Err(ParticipantAuthError::Conflict(msg)) => {
            let card = render_masuk_card(&event.judul, "masuk", &form.email, "", Some(&msg), None);
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/masuk",
                    "Masuk peserta",
                    HERO_MASUK.0,
                    HERO_MASUK.1,
                    &card,
                ),
                StatusCode::CONFLICT,
            ))
        }
        Err(ParticipantAuthError::Validation(_, msg)) => {
            let card = render_masuk_card(&event.judul, "masuk", &form.email, "", Some(&msg), None);
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/masuk",
                    "Masuk peserta",
                    HERO_MASUK.0,
                    HERO_MASUK.1,
                    &card,
                ),
                StatusCode::UNPROCESSABLE_ENTITY,
            ))
        }
        Err(ParticipantAuthError::InvalidToken) => Err(laravel::abort(400)),
        Err(ParticipantAuthError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn signup(
    session: Session,
    Params(subdomain): Params<String>,
    Valid(form): Valid<ParticipantSignupForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    let (_tpl, organizer_raw, _accent, _font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
    if phase == EventPhase::Archived {
        return Ok(render_auth_conflict(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/masuk",
            "Event telah selesai dan diarsipkan.",
        ));
    }

    match signup_participant(
        event.id,
        &form.nama,
        &form.email,
        form.whatsapp.as_deref(),
        form.asal_instansi.as_deref(),
        &form.password,
        &form.password_confirmation,
    )
    .await
    {
        Ok(SignupOutcome::Created(participant)) => {
            login_portal_participant(&session, &participant)?;
            Ok(redirect_see_other("/peserta"))
        }
        Ok(SignupOutcome::NeutralNotice) => {
            let card = render_masuk_card(
                &event.judul,
                "masuk",
                &form.email,
                "",
                None,
                Some(NEUTRAL_NOTICE),
            );
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/masuk",
                    "Cek email Anda",
                    HERO_MASUK.0,
                    HERO_MASUK.1,
                    &card,
                ),
                StatusCode::OK,
            ))
        }
        Err(ParticipantAuthError::Validation(_, msg)) => {
            let card = render_masuk_card(
                &event.judul,
                "daftar",
                &form.email,
                &form.nama,
                Some(&msg),
                None,
            );
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/masuk",
                    "Buat akun peserta",
                    HERO_DAFTAR.0,
                    HERO_DAFTAR.1,
                    &card,
                ),
                StatusCode::UNPROCESSABLE_ENTITY,
            ))
        }
        Err(ParticipantAuthError::NotFound) => Err(laravel::abort(404)),
        Err(ParticipantAuthError::Conflict(msg)) => {
            let card = render_masuk_card(
                &event.judul,
                "daftar",
                &form.email,
                &form.nama,
                Some(&msg),
                None,
            );
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/masuk",
                    "Buat akun peserta",
                    HERO_DAFTAR.0,
                    HERO_DAFTAR.1,
                    &card,
                ),
                StatusCode::CONFLICT,
            ))
        }
        Err(ParticipantAuthError::InvalidCredentials | ParticipantAuthError::InvalidToken) => {
            Err(laravel::abort(400))
        }
        Err(ParticipantAuthError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn show_forgot(Params(subdomain): Params<String>) -> laravel::Result<Response> {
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
        return Err(laravel::abort(404));
    }

    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
    let card = format!(
        r#"<h2 class="card-title">Lupa kata sandi</h2>
<p style="margin:0 0 16px;font-size:14px;color:var(--muted);">Masukkan email Anda untuk menerima tautan aktivasi atau atur ulang kata sandi.</p>
<form method="post" action="/lupa-sandi-peserta">
<input type="hidden" name="_token" value="{csrf_esc}">
<div class="field"><label for="fp-email">Email</label><input id="fp-email" name="email" type="email" required maxlength="255" placeholder="email@contoh.com" class="input"></div>
<button type="submit" class="btn-primary">Kirim Tautan</button>
</form>
<div class="divider"><a href="/masuk" class="btn-ghost">Kembali ke Masuk</a></div>"#
    );
    Ok(no_store_html(
        render_auth_shell(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/lupa-sandi-peserta",
            "Lupa kata sandi",
            HERO_FORGOT.0,
            HERO_FORGOT.1,
            &card,
        ),
        StatusCode::OK,
    ))
}

pub async fn send_reset(
    Params(subdomain): Params<String>,
    Valid(form): Valid<ParticipantForgotForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    let (_tpl, organizer_raw, _accent, _font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
    if phase == EventPhase::Archived {
        return Ok(render_auth_conflict(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/lupa-sandi-peserta",
            "Event telah selesai dan diarsipkan.",
        ));
    }

    if let Err(err) = request_password_reset_or_activation(event.id, &form.email).await {
        tracing::error!(
            event_id = event.id,
            error = ?err,
            "participant reset request failed"
        );
    }
    let card = format!(
        r#"<h2 class="card-title">Cek email Anda</h2>
<div class="alert-ok" role="status">{NEUTRAL_NOTICE}</div>
<a href="/masuk" class="btn-primary">Kembali ke Masuk</a>"#
    );
    Ok(no_store_html(
        render_auth_shell(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/lupa-sandi-peserta",
            "Tautan terkirim",
            HERO_FORGOT.0,
            HERO_FORGOT.1,
            &card,
        ),
        StatusCode::OK,
    ))
}

pub async fn show_reset(Params((subdomain, token)): Params<(String, String)>) -> laravel::Result<Response> {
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
        return Err(laravel::abort(404));
    }
    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
    let tok_esc = escape_html(token.trim());
    let card = format!(
        r#"<h2 class="card-title">Tetapkan kata sandi baru</h2>
<form method="post" action="/reset-sandi-peserta/{tok_esc}">
<input type="hidden" name="_token" value="{csrf_esc}">
<div class="field"><label for="rs-pw">Kata sandi baru</label><input id="rs-pw" name="password" type="password" required minlength="8" autocomplete="new-password" placeholder="Minimal 8 karakter" class="input"></div>
<div class="field"><label for="rs-pw2">Konfirmasi kata sandi</label><input id="rs-pw2" name="password_confirmation" type="password" required minlength="8" autocomplete="new-password" placeholder="Ulangi kata sandi baru" class="input"></div>
<button type="submit" class="btn-primary">Simpan &amp; Masuk</button>
</form>"#
    );
    Ok(no_store_html(
        render_auth_shell(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/reset-sandi-peserta",
            "Atur kata sandi",
            HERO_RESET.0,
            HERO_RESET.1,
            &card,
        ),
        StatusCode::OK,
    ))
}

pub async fn reset(
    session: Session,
    Params((subdomain, token)): Params<(String, String)>,
    Valid(form): Valid<ParticipantResetForm>,
) -> laravel::Result<Response> {
    let (event, phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    let (_tpl, organizer_raw, _accent, _font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
    if phase == EventPhase::Archived {
        return Ok(render_auth_conflict(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/reset-sandi-peserta",
            "Event telah selesai dan diarsipkan.",
        ));
    }

    match consume_token_and_set_password(
        event.id,
        &token,
        &form.password,
        &form.password_confirmation,
    )
    .await
    {
        Ok(participant) => {
            login_portal_participant(&session, &participant)?;
            Ok(redirect_see_other("/peserta"))
        }
        Err(ParticipantAuthError::InvalidToken) => {
            let card = r#"<h2 class="card-title">Tautan tidak berlaku</h2>
<div class="alert-err" role="alert">Tautan aktivasi atau atur ulang kata sandi tidak valid atau sudah kedaluwarsa.</div>
<a href="/lupa-sandi-peserta" class="btn-primary">Minta Tautan Baru</a>"#;
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/reset-sandi-peserta",
                    "Tautan tidak berlaku",
                    HERO_RESET.0,
                    HERO_RESET.1,
                    card,
                ),
                StatusCode::UNPROCESSABLE_ENTITY,
            ))
        }
        Err(ParticipantAuthError::Validation(_, msg)) => {
            let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
            let tok_esc = escape_html(token.trim());
            let msg_esc = escape_html(&msg);
            let card = format!(
                r#"<h2 class="card-title">Tetapkan kata sandi baru</h2>
<div class="alert-err" role="alert">{msg_esc}</div>
<form method="post" action="/reset-sandi-peserta/{tok_esc}">
<input type="hidden" name="_token" value="{csrf_esc}">
<div class="field"><label for="rs-pw">Kata sandi baru</label><input id="rs-pw" name="password" type="password" required minlength="8" autocomplete="new-password" class="input"></div>
<div class="field"><label for="rs-pw2">Konfirmasi kata sandi</label><input id="rs-pw2" name="password_confirmation" type="password" required minlength="8" autocomplete="new-password" class="input"></div>
<button type="submit" class="btn-primary">Simpan &amp; Masuk</button>
</form>"#
            );
            Ok(no_store_html(
                render_auth_shell(
                    &event,
                    &organizer_raw,
                    logo_tok.as_deref(),
                    "/reset-sandi-peserta",
                    "Atur kata sandi",
                    HERO_RESET.0,
                    HERO_RESET.1,
                    &card,
                ),
                StatusCode::UNPROCESSABLE_ENTITY,
            ))
        }
        Err(ParticipantAuthError::NotFound) => Err(laravel::abort(404)),
        Err(ParticipantAuthError::Conflict(msg)) => Ok(render_auth_conflict(
            &event,
            &organizer_raw,
            logo_tok.as_deref(),
            "/reset-sandi-peserta",
            &msg,
        )),
        Err(ParticipantAuthError::InvalidCredentials) => Err(laravel::abort(400)),
        Err(ParticipantAuthError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn logout(
    session: Session,
    Params(subdomain): Params<String>,
) -> laravel::Result<Response> {
    let (event, _phase) = resolve_portal_event(&subdomain).await?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(laravel::abort(404));
    }
    logout_portal_participant(&session)?;
    Ok(redirect_see_other("/masuk"))
}
