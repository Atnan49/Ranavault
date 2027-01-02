use std::collections::BTreeMap;

use laravel::http::{Response, StatusCode, UploadedFile, header};
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use super::participant_auth::current_portal_participant;
use super::{escape_html, format_rupiah, load_branding_and_tokens, resolve_portal_event};
use crate::actions::categories::resolve_active_wave;
use crate::actions::events::EventPhase;
use crate::actions::registrations::{
    AnswerFileUpload, FullRegisterError, FullRegistrationInput, TeamMemberInput,
    format_wib_timestamp, reserve_seat_full,
};
use crate::models::{Category, Event, FormField, PriceWave};

#[laravel::input]
#[validate(anyone)]
#[derive(Clone, Default)]
pub struct MemberFormInput {
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub whatsapp: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct PortalRegisterForm {
    #[serde(default)]
    pub idempotency_key: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub whatsapp: String,
    #[serde(default)]
    pub asal_instansi: String,
    pub nama_tim: Option<String>,
    #[serde(default)]
    pub members: Vec<MemberFormInput>,
    #[serde(default)]
    pub answers: BTreeMap<String, Value>,
    #[serde(default)]
    pub answer_files: BTreeMap<String, UploadedFile>,
    pub persetujuan_data: Option<String>,
    pub di_bawah_umur: Option<String>,
    pub persetujuan_wali: Option<String>,
    pub nama_wali: Option<String>,
}

fn is_checked(val: Option<&str>) -> bool {
    matches!(
        val.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "on" | "true" | "yes")
    )
}

#[derive(Default)]
struct FormValues {
    idempotency_key: String,
    nama: String,
    email: String,
    whatsapp: String,
    asal_instansi: String,
    nama_tim: String,
    members: Vec<MemberFormInput>,
    answers_text: BTreeMap<u64, String>,
    answers_multi: BTreeMap<u64, Vec<String>>,
    persetujuan_data: bool,
    di_bawah_umur: bool,
    persetujuan_wali: bool,
    nama_wali: String,
}

fn field_error_html(errors: &BTreeMap<String, String>, key: &str) -> String {
    errors
        .get(key)
        .map(|msg| format!(r#"<p class="field-err" role="alert">{}</p>"#, escape_html(msg)))
        .unwrap_or_default()
}

fn render_daftar_page(
    event: &Event,
    organizer_raw: &str,
    logo_tok: Option<&str>,
    category: &Category,
    active_wave: Option<&PriceWave>,
    fields: &[FormField],
    values: &FormValues,
    errors: &BTreeMap<String, String>,
    general_error: Option<&str>,
    email_locked: bool,
) -> String {
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let title = escape_html(&event.judul);
    let organizer = escape_html(organizer_raw);
    let cat_name = escape_html(&category.nama);
    let cat_slug = escape_html(category.slug.as_deref().unwrap_or(""));
    let host_label = escape_html(&format!("{}.{portal_base}/kategori/{cat_slug}/daftar", event.subdomain));
    let is_team = category.jenis == "tim";
    let step1_label = if is_team { "01 Data tim" } else { "01 Data peserta" };
    let logo_html = logo_tok
        .map(|tok| {
            let src = escape_html(&format!("/media/{tok}"));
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

    let live_price = active_wave.map(|w| w.harga).unwrap_or(category.harga);
    let price_str = format_rupiah(live_price);
    let wave_label = active_wave
        .map(|w| escape_html(&w.nama))
        .unwrap_or_else(|| "Harga reguler".to_owned());
    let remaining = (category.kuota - category.terisi).max(0);
    let close_label = category
        .tutup_pada
        .map(format_wib_timestamp)
        .unwrap_or_else(|| "Mengikuti jadwal event".to_owned());
    let ttl_hours = match event.batas_bayar_jam {
        12 => 12,
        48 => 48,
        _ => 24,
    };

    let mut team_html = String::new();
    if is_team {
        let extra_min = (category.anggota_min - 1).max(0) as usize;
        let extra_max = (category.anggota_maks - 1).max(0) as usize;
        let mut rendered_members = values.members.clone();
        while rendered_members.len() < extra_min {
            rendered_members.push(MemberFormInput::default());
        }
        let mut member_blocks = String::new();
        for (i, m) in rendered_members.iter().enumerate() {
            let slot = i + 2;
            let mn = escape_html(&m.nama);
            let me = escape_html(&m.email);
            let mw = escape_html(&m.whatsapp);
            let remove_btn = if i >= extra_min {
                format!(
                    r#"<button type="button" class="link-danger" onclick="removeMember(this)">Hapus</button>"#
                )
            } else {
                String::new()
            };
            let err_n = field_error_html(errors, &format!("members.{i}.nama"));
            let err_e = field_error_html(errors, &format!("members.{i}.email"));
            let err_w = field_error_html(errors, &format!("members.{i}.whatsapp"));
            member_blocks.push_str(&format!(
                r#"<div class="member-block" data-member-idx="{i}">
<div class="member-head"><h3>Anggota {slot}</h3>{remove_btn}</div>
<div class="grid-2">
<div class="field"><label for="m-nama-{i}">Nama lengkap</label><input id="m-nama-{i}" name="members[{i}][nama]" type="text" maxlength="120" value="{mn}" class="input">{err_n}</div>
<div class="field"><label for="m-wa-{i}">Nomor WhatsApp</label><input id="m-wa-{i}" name="members[{i}][whatsapp]" type="tel" inputmode="tel" maxlength="32" value="{mw}" class="input">{err_w}</div>
</div>
<div class="field"><label for="m-email-{i}">Email</label><input id="m-email-{i}" name="members[{i}][email]" type="email" maxlength="255" value="{me}" class="input">{err_e}</div>
</div>"#
            ));
        }
        let members_err = field_error_html(errors, "members");
        let add_btn = if extra_max > extra_min {
            format!(
                r#"<button type="button" id="add-member-btn" class="btn-ghost" data-max="{extra_max}" onclick="addMember()">+ Tambah anggota</button>"#
            )
        } else {
            String::new()
        };
        team_html = format!(
            r#"<div id="members-list">{member_blocks}</div>
{members_err}
<div class="member-footer">
<p class="hint">Maksimal {} orang per tim (termasuk ketua).</p>
{add_btn}
</div>"#,
            category.anggota_maks
        );
    }

    let mut fields_html = String::new();
    for f in fields {
        let fid = f.id;
        let label = escape_html(&f.label);
        let req_attr = if f.wajib { "required" } else { "" };
        let req_mark = if f.wajib { " *" } else { " (opsional)" };
        let err_html = field_error_html(errors, &format!("answers.{fid}"));
        let current_val = values
            .answers_text
            .get(&fid)
            .map(String::as_str)
            .unwrap_or("");
        let current_esc = escape_html(current_val);

        let control = match f.jenis.as_str() {
            "teks_panjang" => format!(
                r#"<textarea id="ans-{fid}" name="answers[{fid}]" rows="3" maxlength="2000" {req_attr} class="input textarea">{current_esc}</textarea>"#
            ),
            "angka" => format!(
                r#"<input id="ans-{fid}" name="answers[{fid}]" type="number" inputmode="decimal" value="{current_esc}" {req_attr} class="input">"#
            ),
            "tanggal" => format!(
                r#"<input id="ans-{fid}" name="answers[{fid}]" type="date" value="{current_esc}" {req_attr} class="input">"#
            ),
            "whatsapp" => format!(
                r#"<input id="ans-{fid}" name="answers[{fid}]" type="tel" inputmode="tel" maxlength="32" value="{current_esc}" {req_attr} class="input">"#
            ),
            "pilihan_tunggal" => {
                let mut opts = String::new();
                if let Some(arr) = f.opsi_json.as_array() {
                    for (idx, item) in arr.iter().enumerate() {
                        if let Some(s) = item.as_str() {
                            let se = escape_html(s);
                            let checked = if current_val == s { "checked" } else { "" };
                            let r_req = if f.wajib && idx == 0 { "required" } else { "" };
                            opts.push_str(&format!(
                                r#"<label class="choice-row"><input type="radio" name="answers[{fid}]" value="{se}" {checked} {r_req}><span>{se}</span></label>"#
                            ));
                        }
                    }
                }
                format!(r#"<fieldset class="choice-group"><legend class="field-legend">{label}{req_mark}</legend>{opts}</fieldset>"#)
            }
            "pilihan_ganda" => {
                let picked = values.answers_multi.get(&fid);
                let mut opts = String::new();
                if let Some(arr) = f.opsi_json.as_array() {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            let se = escape_html(s);
                            let checked = if picked.is_some_and(|v| v.iter().any(|p| p == s)) {
                                "checked"
                            } else {
                                ""
                            };
                            opts.push_str(&format!(
                                r#"<label class="choice-row"><input type="checkbox" name="answers[{fid}][]" value="{se}" {checked}><span>{se}</span></label>"#
                            ));
                        }
                    }
                }
                format!(r#"<fieldset class="choice-group"><legend class="field-legend">{label}{req_mark}</legend>{opts}</fieldset>"#)
            }
            "unggah_berkas" => format!(
                r#"<div class="upload-card"><input id="ans-file-{fid}" name="answer_files[{fid}]" type="file" accept=".pdf,.png,.jpg,.jpeg,.webp,application/pdf,image/png,image/jpeg,image/webp" {req_attr} class="file-input" onchange="updateFileHint(this)"><p class="upload-meta">PDF, PNG, JPG, atau WebP, maks. 5 MB. Disimpan privat dan hanya dapat dibuka panitia event ini.</p></div>"#
            ),
            _ => format!(
                r#"<input id="ans-{fid}" name="answers[{fid}]" type="text" maxlength="2000" value="{current_esc}" {req_attr} class="input">"#
            ),
        };

        let wrapper = match f.jenis.as_str() {
            "pilihan_tunggal" | "pilihan_ganda" => {
                format!(r#"<div class="field">{control}{err_html}</div>"#)
            }
            "unggah_berkas" => format!(
                r#"<div class="field"><label for="ans-file-{fid}">{label}{req_mark}</label>{control}{err_html}</div>"#
            ),
            _ => format!(
                r#"<div class="field"><label for="ans-{fid}">{label}{req_mark}</label>{control}{err_html}</div>"#
            ),
        };
        fields_html.push_str(&wrapper);
    }

    if fields_html.is_empty() {
        fields_html.push_str(
            r#"<p class="hint">Panitia tidak menambahkan pertanyaan tambahan untuk event ini. Silakan centang persetujuan data pribadi di bawah lalu lanjutkan.</p>"#,
        );
    }

    let bank_summary = match (&event.bank_nama, &event.rekening_atas_nama) {
        (Some(bank), Some(an)) if !bank.trim().is_empty() => format!(
            "<p class=\"hint\">Metode transfer tujuan: <strong>{}</strong> a.n. <strong>{}</strong>.</p>",
            escape_html(bank),
            escape_html(an)
        ),
        _ => "<p class=\"hint\">Nomor rekening dan/atau QRIS panitia akan tampil lengkap pada halaman status setelah formulir dikirim.</p>".to_owned(),
    };

    let step3_copy = if live_price == 0 {
        "<p class=\"lead\">Kategori ini gratis. Setelah formulir dikirim, pendaftaran Anda langsung tercatat sebagai lunas.</p>".to_owned()
    } else {
        format!(
            "<p class=\"lead\">Setelah formulir dikirim, kursi Anda ditahan selama {ttl_hours} jam. Nomor rekening lengkap, QRIS (jika tersedia), kode unik 3 digit, dan unggah bukti transfer langsung tampil di halaman status.</p>{bank_summary}"
        )
    };

    let gen_err_html = general_error
        .map(|m| format!(r#"<div class="alert-err" role="alert">{}</div>"#, escape_html(m)))
        .unwrap_or_default();
    let has_err = general_error.is_some() || !errors.is_empty();
    let init_step_attr = if has_err { "data-has-errors=\"1\"" } else { "" };

    let idem = escape_html(&values.idempotency_key);
    let csrf_esc = escape_html(&laravel::session::csrf_token().unwrap_or_default());
    let email_readonly_attr = if email_locked { "readonly" } else { "" };
    let email_hint_html = if email_locked {
        r#"<p class="hint">Email dikunci sesuai akun peserta Anda yang sedang masuk.</p>"#
    } else {
        ""
    };
    let nama_val = escape_html(&values.nama);
    let email_val = escape_html(&values.email);
    let wa_val = escape_html(&values.whatsapp);
    let inst_val = escape_html(&values.asal_instansi);
    let tim_val = escape_html(&values.nama_tim);
    let wali_val = escape_html(&values.nama_wali);
    let consent_chk = if values.persetujuan_data { "checked" } else { "" };
    let minor_chk = if values.di_bawah_umur { "checked" } else { "" };
    let wali_chk = if values.persetujuan_wali { "checked" } else { "" };
    let wali_display = if values.di_bawah_umur { "block" } else { "none" };

    let err_nama_tim = field_error_html(errors, "nama_tim");
    let err_inst = field_error_html(errors, "asal_instansi");
    let err_nama = field_error_html(errors, "nama");
    let err_email = field_error_html(errors, "email");
    let err_wa = field_error_html(errors, "whatsapp");
    let err_consent = field_error_html(errors, "persetujuan_data");
    let err_wali_nama = field_error_html(errors, "nama_wali");
    let err_wali_chk = field_error_html(errors, "persetujuan_wali");

    let team_top_fields = if is_team {
        format!(
            r#"<div class="grid-2">
<div class="field"><label for="nama_tim">Nama tim *</label><input id="nama_tim" name="nama_tim" type="text" required maxlength="120" value="{tim_val}" placeholder="Contoh: Tim Nusantara" class="input">{err_nama_tim}</div>
<div class="field"><label for="asal_instansi">Asal perguruan tinggi / instansi *</label><input id="asal_instansi" name="asal_instansi" type="text" required maxlength="160" value="{inst_val}" placeholder="Contoh: Universitas Nusantara" class="input">{err_inst}</div>
</div>
<h3 class="sub-heading">Ketua tim</h3>"#
        )
    } else {
        format!(
            r#"<div class="field"><label for="asal_instansi">Asal instansi / sekolah / kampus *</label><input id="asal_instansi" name="asal_instansi" type="text" required maxlength="160" value="{inst_val}" placeholder="Contoh: Universitas Nusantara" class="input">{err_inst}</div>"#
        )
    };

    let fee_row_label = if is_team { "Biaya per tim" } else { "Biaya pendaftaran" };
    let leader_heading_text = if is_team { "Data tim" } else { "Data peserta" };
    let has_file_fields = fields.iter().any(|f| f.jenis == "unggah_berkas");
    let extra_confirm_rows = format!(
        "{}{}",
        if is_team {
            r#"<div class="summary-row"><span>Anggota tim</span><strong id="cf-members">-</strong></div>"#
        } else {
            ""
        },
        if has_file_fields {
            r#"<div class="summary-row"><span>Berkas terlampir</span><strong id="cf-files">-</strong></div>"#
        } else {
            ""
        },
    );
    let q_count_hint = format!(
        r#"{extra_confirm_rows}<div class="summary-row"><span>{fee_row_label}</span><strong>{price_str}</strong></div>"#
    );

    format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<title>Daftar {cat_name} | {title}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap" rel="stylesheet">
<style>
:root {{
  --bg: #090A0C; --surface: #131417; --surface-2: #1A1B1D;
  --line: #1E2024; --line-soft: #262830;
  --ink: #FEFFFF; --muted: #AFB0B2; --accent: #DAC6F9; --mint: #A6E8CD;
  --warn: #FBE180; --danger: #FCA5A5; --danger-bg: #2A1215;
  --font-serif: 'Instrument Serif', Georgia, serif;
  --font-sans: 'Inter', system-ui, -apple-system, sans-serif;
  --font-mono: 'JetBrains Mono', ui-monospace, monospace;
}}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; background: var(--bg); color: var(--ink); font-family: var(--font-sans); line-height: 1.55; overflow-x: hidden; }}
a[href], button:not(:disabled), input[type="checkbox"], input[type="radio"], label {{ cursor: pointer; }}
:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
.sr-only {{ position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0,0,0,0); }}
.topbar {{ border-bottom: 1px solid var(--line); background: var(--bg); }}
.topbar-in {{ max-width: 1120px; margin: 0 auto; padding: 14px 20px; display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }}
.brand-link {{ display: inline-flex; align-items: center; gap: 10px; color: var(--ink); text-decoration: none; min-height: 44px; min-width: 0; }}
.brand-logo {{ width: 28px; height: 28px; border-radius: 6px; object-fit: cover; flex-shrink: 0; }}
.brand-mark {{ width: 28px; height: 28px; border-radius: 6px; background: var(--accent); color: #0C0C0F; font-weight: 600; display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }}
.brand-title {{ font-weight: 600; font-size: 15px; }}
.brand-host {{ font-family: var(--font-mono); font-size: 12px; color: var(--muted); overflow-wrap: anywhere; }}
.back-link {{ display: inline-flex; align-items: center; min-height: 44px; color: var(--accent); text-decoration: none; font-size: 14px; font-weight: 500; }}
.stepbar {{ border-bottom: 1px solid var(--line); }}
.stepbar-in {{ max-width: 1120px; margin: 0 auto; padding: 0 20px; display: flex; gap: 20px; overflow-x: auto; }}
.step-tab {{ background: none; border: none; border-bottom: 2px solid transparent; color: var(--muted); font-family: var(--font-sans); font-size: 14px; font-weight: 500; min-height: 48px; padding: 0 2px; white-space: nowrap; }}
.step-tab[aria-current="step"] {{ color: var(--ink); border-bottom-color: var(--accent); }}
.wrap {{ max-width: 1120px; margin: 0 auto; padding: 32px 20px 64px; display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 36px; align-items: start; }}
h1 {{ font-family: var(--font-serif); font-size: clamp(32px, 4vw, 44px); line-height: 1.1; font-weight: 400; margin: 0 0 24px; letter-spacing: -0.01em; }}
h2 {{ font-family: var(--font-serif); font-size: clamp(28px, 3vw, 36px); line-height: 1.15; font-weight: 400; margin: 0 0 20px; }}
h3 {{ font-size: 16px; font-weight: 600; margin: 0; color: var(--ink); }}
.sub-heading {{ margin: 22px 0 12px; padding-top: 16px; border-top: 1px solid var(--line); }}
.lead {{ color: var(--muted); font-size: 15px; margin: 0 0 18px; }}
.hint {{ color: var(--muted); font-size: 13px; margin: 8px 0 0; }}
.field {{ margin-bottom: 16px; min-width: 0; }}
.field label, .field-legend {{ display: block; font-size: 13px; color: var(--muted); margin-bottom: 6px; font-weight: 500; padding: 0; }}
.input {{ width: 100%; min-height: 46px; border-radius: 8px; border: 1px solid var(--line-soft); background: var(--surface); color: var(--ink); font-family: inherit; font-size: 16px; padding: 10px 14px; }}
.input:hover {{ border-color: #3E414C; }}
.textarea {{ min-height: 96px; resize: vertical; }}
.grid-2 {{ display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }}
.member-block {{ border-top: 1px solid var(--line); margin-top: 20px; padding-top: 18px; }}
.member-head {{ display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; gap: 12px; }}
.member-footer {{ display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; margin: 14px 0 20px; }}
.link-danger {{ background: none; border: none; color: var(--danger); font-size: 13px; font-weight: 500; min-height: 44px; padding: 0 8px; }}
.upload-card {{ border: 1px solid var(--mint); background: rgba(166, 232, 205, 0.05); border-radius: 10px; padding: 14px; }}
.file-input {{ width: 100%; color: var(--ink); font-size: 14px; min-height: 44px; }}
.upload-meta {{ color: var(--mint); font-size: 12px; margin: 6px 0 0; }}
.choice-group {{ border: none; padding: 0; margin: 0; display: grid; gap: 8px; }}
.choice-row {{ display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 8px 12px; border: 1px solid var(--line-soft); border-radius: 8px; background: var(--surface); color: var(--ink); font-size: 15px; }}
.choice-row input {{ width: 18px; height: 18px; accent-color: var(--accent); flex-shrink: 0; }}
.consent-box {{ border: 1px solid var(--line-soft); background: var(--surface); border-radius: 10px; padding: 14px; margin: 18px 0 12px; display: flex; gap: 12px; align-items: flex-start; min-height: 44px; }}
.consent-box input {{ width: 18px; height: 18px; accent-color: var(--accent); margin-top: 3px; flex-shrink: 0; }}
.consent-box span {{ font-size: 14px; color: var(--ink); }}
.minor-panel {{ border: 1px solid var(--line-soft); border-radius: 10px; padding: 14px; margin-bottom: 16px; background: var(--surface-2); }}
.actions {{ display: flex; flex-wrap: wrap; gap: 10px; margin-top: 24px; }}
.btn-primary {{ display: inline-flex; align-items: center; justify-content: center; min-height: 46px; padding: 0 24px; border-radius: 999px; border: none; background: #FDFDFD; color: #0C0C0F; font-family: inherit; font-size: 15px; font-weight: 600; }}
.btn-primary:hover {{ background: #E9E9EC; }}
.btn-ghost {{ display: inline-flex; align-items: center; justify-content: center; min-height: 46px; padding: 0 20px; border-radius: 999px; border: 1px solid var(--line-soft); background: var(--surface); color: var(--ink); font-family: inherit; font-size: 14px; font-weight: 500; }}
.btn-ghost:hover {{ border-color: #4A4E5A; }}
.summary-card {{ background: var(--surface); border: 1px solid var(--line); border-radius: 12px; padding: 22px; position: sticky; top: 20px; }}
.summary-title {{ font-family: var(--font-serif); font-size: 24px; font-weight: 400; margin: 0 0 14px; }}
.summary-row {{ display: flex; justify-content: space-between; gap: 12px; padding: 8px 0; font-size: 14px; border-bottom: 1px solid var(--line); }}
.summary-row span {{ color: var(--muted); }}
.summary-row strong {{ font-family: var(--font-mono); font-size: 13px; text-align: right; color: var(--ink); }}
.summary-quota {{ color: var(--accent); font-size: 13px; font-weight: 600; margin: 14px 0 6px; }}
.confirm-box {{ background: var(--surface); border: 1px solid var(--line); border-radius: 12px; padding: 18px; margin-bottom: 18px; }}
.alert-err {{ background: var(--danger-bg); border: 1px solid #6E252C; color: var(--danger); border-radius: 10px; padding: 12px 14px; font-size: 14px; margin-bottom: 18px; }}
.field-err {{ color: var(--danger); font-size: 13px; margin: 6px 0 0; }}
.footer {{ border-top: 1px solid var(--line); }}
.footer-in {{ max-width: 1120px; margin: 0 auto; padding: 18px 20px; display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; font-size: 13px; color: var(--muted); }}
.footer a {{ color: var(--danger); text-decoration: none; }}
.step-panel {{ display: block; }}
.js-steps .step-panel {{ display: none; }}
.js-steps .step-panel.active {{ display: block; }}
@media (max-width: 860px) {{
  .wrap {{ grid-template-columns: minmax(0, 1fr); gap: 24px; padding-top: 22px; }}
  .summary-card {{ position: static; }}
  .grid-2 {{ grid-template-columns: minmax(0, 1fr); }}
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
<a href="/kategori/{cat_slug}" class="back-link">&larr; Detail Kategori</a>
</div>
</header>

<nav class="stepbar" aria-label="Langkah pendaftaran">
<div class="stepbar-in">
<button type="button" class="step-tab" data-step-btn="1" aria-current="step" onclick="goStep(1)">{step1_label}</button>
<button type="button" class="step-tab" data-step-btn="2" onclick="goStep(2)">02 Pertanyaan panitia</button>
<button type="button" class="step-tab" data-step-btn="3" onclick="goStep(3)">03 Konfirmasi &amp; Kirim</button>
</div>
</nav>

<main class="wrap">
<section>
{gen_err_html}
<form id="daftar-form" method="post" action="/kategori/{cat_slug}/daftar" enctype="multipart/form-data" novalidate {init_step_attr}>
<input type="hidden" name="_token" value="{csrf_esc}">
<input type="hidden" name="idempotency_key" value="{idem}">

<div class="step-panel active" data-step="1">
<h1>{leader_heading_text}</h1>
{team_top_fields}
<div class="grid-2">
<div class="field"><label for="nama">Nama lengkap *</label><input id="nama" name="nama" type="text" required maxlength="120" autocomplete="name" value="{nama_val}" class="input">{err_nama}</div>
<div class="field"><label for="whatsapp">Nomor WhatsApp *</label><input id="whatsapp" name="whatsapp" type="tel" inputmode="tel" required maxlength="32" autocomplete="tel" value="{wa_val}" placeholder="0812xxxxxxxx" class="input">{err_wa}</div>
</div>
<div class="field"><label for="email">Email *</label><input id="email" name="email" type="email" required maxlength="255" autocomplete="email" value="{email_val}" placeholder="nama@email.com" {email_readonly_attr} class="input">{email_hint_html}{err_email}</div>
{team_html}
<div class="actions">
<button type="button" class="btn-primary" onclick="goStep(2)">Lanjut ke Pertanyaan</button>
</div>
</div>

<div class="step-panel" data-step="2">
<h2>Pertanyaan panitia</h2>
{fields_html}

<label class="consent-box">
<input type="checkbox" name="persetujuan_data" value="1" required {consent_chk}>
<span>Saya setuju data pendaftaran dipakai <strong>{organizer}</strong> untuk penyelenggaraan <strong>{title}</strong> sesuai kebijakan privasi panitia.</span>
</label>
{err_consent}

<label class="consent-box">
<input type="checkbox" id="minor-toggle" name="di_bawah_umur" value="1" {minor_chk} onchange="toggleMinor(this)">
<span>Peserta berusia di bawah 18 tahun (perlu persetujuan orang tua/wali).</span>
</label>

<div id="minor-panel" class="minor-panel" style="display:{wali_display};">
<div class="field">
<label for="nama_wali">Nama lengkap orang tua / wali *</label>
<input id="nama_wali" name="nama_wali" type="text" maxlength="120" value="{wali_val}" class="input">
{err_wali_nama}
</div>
<label class="consent-box" style="margin:0;">
<input type="checkbox" id="wali-consent" name="persetujuan_wali" value="1" {wali_chk}>
<span>Orang tua/wali telah mengetahui dan menyetujui keikutsertaan peserta.</span>
</label>
{err_wali_chk}
</div>

<div class="actions">
<button type="button" class="btn-ghost" onclick="goStep(1)">Kembali</button>
<button type="button" class="btn-primary" onclick="goStep(3)">Lanjut ke Konfirmasi</button>
</div>
</div>

<div class="step-panel" data-step="3">
<h2>Konfirmasi &amp; kirim</h2>
{step3_copy}
<div class="confirm-box">
<div class="summary-row"><span>Peserta / Ketua</span><strong id="cf-nama">{nama_val}</strong></div>
<div class="summary-row"><span>Email</span><strong id="cf-email">{email_val}</strong></div>
<div class="summary-row"><span>Instansi</span><strong id="cf-inst">{inst_val}</strong></div>
{q_count_hint}
<div class="summary-row"><span>Biaya platform</span><strong style="color:var(--mint);">Rp0</strong></div>
</div>
<div class="actions">
<button type="button" class="btn-ghost" onclick="goStep(2)">Kembali</button>
<button type="submit" class="btn-primary" id="submit-btn">Kirim Pendaftaran</button>
</div>
</div>
</form>
</section>

<aside class="summary-card" aria-label="Ringkasan pendaftaran">
<h2 class="summary-title">Pendaftaran Anda</h2>
<div class="summary-row"><span>Cabang</span><strong>{cat_name}</strong></div>
<div class="summary-row"><span>Gelombang</span><strong>{wave_label}</strong></div>
<div class="summary-row"><span>{fee_row_label}</span><strong>{price_str}</strong></div>
<div class="summary-row"><span>Ditutup</span><strong>{close_label}</strong></div>
<p class="summary-quota">Sisa {remaining} kuota</p>
<p class="hint">Kuota Anda ditahan {ttl_hours} jam setelah formulir dikirim.</p>
</aside>
</main>

<footer class="footer">
<div class="footer-in">
<span>{organizer} &middot; {title}</span>
<a href="/">Kembali ke Beranda</a>
</div>
</footer>

<script>
(function() {{
  var form = document.getElementById('daftar-form');
  if (form && !form.hasAttribute('data-has-errors')) {{
    form.classList.add('js-steps');
  }}
  window.goStep = function(n) {{
    if (!form) return;
    form.classList.add('js-steps');
    document.querySelectorAll('.step-panel').forEach(function(p) {{
      p.classList.toggle('active', p.getAttribute('data-step') === String(n));
    }});
    document.querySelectorAll('.step-tab').forEach(function(b) {{
      if (b.getAttribute('data-step-btn') === String(n)) {{
        b.setAttribute('aria-current', 'step');
      }} else {{
        b.removeAttribute('aria-current');
      }}
    }});
    if (n === 3) {{
      var nEl = document.getElementById('nama');
      var eEl = document.getElementById('email');
      var iEl = document.getElementById('asal_instansi');
      if (nEl) document.getElementById('cf-nama').textContent = nEl.value || '-';
      if (eEl) document.getElementById('cf-email').textContent = eEl.value || '-';
      if (iEl) document.getElementById('cf-inst').textContent = iEl.value || '-';
      var mEl = document.getElementById('cf-members');
      if (mEl) {{
        var ml = document.getElementById('members-list');
        var extra = ml ? ml.querySelectorAll('.member-block').length : 0;
        mEl.textContent = (1 + extra) + ' orang';
      }}
      var fEl = document.getElementById('cf-files');
      if (fEl) {{
        var picked = [];
        document.querySelectorAll('.file-input').forEach(function(inp) {{
          if (inp.files && inp.files[0]) picked.push(inp.files[0].name);
        }});
        fEl.textContent = picked.length > 0 ? picked.join(', ') : 'Belum dipilih';
      }}
    }}
    window.scrollTo({{ top: 0, behavior: 'smooth' }});
  }};
  window.toggleMinor = function(cb) {{
    var p = document.getElementById('minor-panel');
    if (p) p.style.display = cb.checked ? 'block' : 'none';
  }};
  window.updateFileHint = function(input) {{
    var meta = input.parentElement && input.parentElement.querySelector('.upload-meta');
    if (!meta || !input.files || !input.files[0]) return;
    var f = input.files[0];
    meta.textContent = f.name + ' (' + Math.max(1, Math.round(f.size / 1024)) + ' KB) siap diunggah privat.';
  }};
  var membersListInit = document.getElementById('members-list');
  var nextMemberIdx = membersListInit ? membersListInit.querySelectorAll('.member-block').length : 0;
  function relabelMembers() {{
    var list = document.getElementById('members-list');
    if (!list) return;
    list.querySelectorAll('.member-block').forEach(function(b, i) {{
      var h = b.querySelector('h3');
      if (h) h.textContent = 'Anggota ' + (i + 2);
    }});
  }}
  window.addMember = function() {{
    var list = document.getElementById('members-list');
    var btn = document.getElementById('add-member-btn');
    if (!list || !btn) return;
    var maxExtra = parseInt(btn.getAttribute('data-max') || '0', 10);
    var blocks = list.querySelectorAll('.member-block');
    if (blocks.length >= maxExtra) return;
    var idx = nextMemberIdx++;
    var slot = blocks.length + 2;
    var div = document.createElement('div');
    div.className = 'member-block';
    div.setAttribute('data-member-idx', String(idx));
    div.innerHTML =
      '<div class="member-head"><h3>Anggota ' + slot + '</h3><button type="button" class="link-danger" onclick="removeMember(this)">Hapus</button></div>' +
      '<div class="grid-2">' +
      '<div class="field"><label for="m-nama-' + idx + '">Nama lengkap</label><input id="m-nama-' + idx + '" name="members[' + idx + '][nama]" type="text" maxlength="120" class="input"></div>' +
      '<div class="field"><label for="m-wa-' + idx + '">Nomor WhatsApp</label><input id="m-wa-' + idx + '" name="members[' + idx + '][whatsapp]" type="tel" inputmode="tel" maxlength="32" class="input"></div>' +
      '</div>' +
      '<div class="field"><label for="m-email-' + idx + '">Email</label><input id="m-email-' + idx + '" name="members[' + idx + '][email]" type="email" maxlength="255" class="input"></div>';
    list.appendChild(div);
    relabelMembers();
  }};
  window.removeMember = function(btn) {{
    var block = btn.closest('.member-block');
    if (block) {{ block.remove(); relabelMembers(); }}
  }};
  if (form) {{
    form.addEventListener('submit', function() {{
      var sb = document.getElementById('submit-btn');
      if (sb) {{ sb.disabled = true; sb.textContent = 'Mengirim...'; }}
    }});
  }}
}})();
</script>
</body>
</html>"##
    )
}

async fn load_daftar_context(
    subdomain: &str,
    slug: &str,
) -> laravel::Result<(Event, EventPhase, String, Option<String>, Category, Option<PriceWave>, bool, Vec<FormField>)>
{
    let (event, phase) = resolve_portal_event(subdomain).await?;
    let (_template_slug, organizer_raw, _accent, _font, logo_tok, _poster_tok) =
        load_branding_and_tokens(&event).await?;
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
    let has_waves = !waves.is_empty();
    let now_ts = laravel::now().timestamp();
    let active_wave = if has_waves {
        resolve_active_wave(&waves, now_ts).cloned()
    } else {
        None
    };

    let fields = FormField::query()
        .filter(
            FormField::event_id.eq(event.id)
                & FormField::diarsipkan_pada.is_null()
                & FormField::is_system.eq(false),
        )
        .order_by(FormField::urutan.asc())
        .order_by(FormField::id.asc())
        .get()
        .await?;

    Ok((event, phase, organizer_raw, logo_tok, category, active_wave, has_waves, fields))
}

pub async fn show(
    session: Session,
    Params((subdomain, slug)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let (event, phase, organizer_raw, logo_tok, category, active_wave, has_waves, fields) =
        load_daftar_context(&subdomain, &slug).await?;
    let now_ts = laravel::now().timestamp();
    let remaining = (category.kuota - category.terisi).max(0);
    if phase != EventPhase::Open
        || remaining == 0
        || (has_waves && active_wave.is_none())
        || category.buka_pada.is_some_and(|t| now_ts < t)
        || category.tutup_pada.is_some_and(|t| now_ts > t)
    {
        return Ok(Redirect::to(&format!("/kategori/{}", category.slug.as_deref().unwrap_or("")))
            .into_response());
    }

    let authed_pt = if event.mode_akses_peserta == "dengan_akun" {
        current_portal_participant(&session, event.id).await?
    } else {
        None
    };
    let email_locked = authed_pt.is_some();
    let values = if let Some(pt) = authed_pt {
        FormValues {
            idempotency_key: laravel::str::uuid().to_string(),
            nama: pt.nama,
            email: pt.email,
            whatsapp: pt.whatsapp.unwrap_or_default(),
            asal_instansi: pt.asal_instansi.unwrap_or_default(),
            ..FormValues::default()
        }
    } else {
        FormValues {
            idempotency_key: laravel::str::uuid().to_string(),
            ..FormValues::default()
        }
    };
    let html = render_daftar_page(
        &event,
        &organizer_raw,
        logo_tok.as_deref(),
        &category,
        active_wave.as_ref(),
        &fields,
        &values,
        &BTreeMap::new(),
        None,
        email_locked,
    );
    Ok(Response::new(html)
        .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .with_header(header::CACHE_CONTROL, "private, no-store"))
}

pub async fn store(
    session: Session,
    Params((subdomain, slug)): Params<(String, String)>,
    Valid(form): Valid<PortalRegisterForm>,
) -> laravel::Result<Response> {
    let (event, _phase, organizer_raw, logo_tok, category, active_wave, _has_waves, fields) =
        load_daftar_context(&subdomain, &slug).await?;
    let authed_pt = if event.mode_akses_peserta == "dengan_akun" {
        current_portal_participant(&session, event.id).await?
    } else {
        None
    };
    let email_locked = authed_pt.is_some();
    let authenticated_participant_id = authed_pt.as_ref().map(|p| p.id);

    let mut answers_text: BTreeMap<u64, String> = BTreeMap::new();
    let mut answers_multi: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for (k, v) in &form.answers {
        let Ok(fid) = k.parse::<u64>() else { continue };
        match v {
            Value::String(s) => {
                answers_text.insert(fid, s.clone());
            }
            Value::Number(n) => {
                answers_text.insert(fid, n.to_string());
            }
            Value::Array(arr) => {
                let items: Vec<String> = arr
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                answers_multi.insert(fid, items);
            }
            _ => {}
        }
    }

    let active_file_ids: std::collections::BTreeSet<u64> = fields
        .iter()
        .filter(|f| f.jenis == "unggah_berkas")
        .map(|f| f.id)
        .collect();
    let mut answers_files: BTreeMap<u64, AnswerFileUpload> = BTreeMap::new();
    for (k, up) in &form.answer_files {
        let Ok(fid) = k.parse::<u64>() else { continue };
        if !active_file_ids.contains(&fid) || up.size() == 0 {
            continue;
        }
        let bytes = up
            .bytes()
            .await
            .map_err(|e| laravel::Error::msg(format!("failed to read upload: {e}")))?;
        answers_files.insert(
            fid,
            AnswerFileUpload {
                original_name: up.client_name().to_owned(),
                bytes,
            },
        );
    }

    let values = FormValues {
        idempotency_key: if form.idempotency_key.trim().is_empty() {
            laravel::str::uuid().to_string()
        } else {
            form.idempotency_key.trim().to_owned()
        },
        nama: form.nama.clone(),
        email: authed_pt
            .as_ref()
            .map(|p| p.email.clone())
            .unwrap_or_else(|| form.email.clone()),
        whatsapp: form.whatsapp.clone(),
        asal_instansi: form.asal_instansi.clone(),
        nama_tim: form.nama_tim.clone().unwrap_or_default(),
        members: form.members.clone(),
        answers_text: answers_text.clone(),
        answers_multi: answers_multi.clone(),
        persetujuan_data: is_checked(form.persetujuan_data.as_deref()),
        di_bawah_umur: is_checked(form.di_bawah_umur.as_deref()),
        persetujuan_wali: is_checked(form.persetujuan_wali.as_deref()),
        nama_wali: form.nama_wali.clone().unwrap_or_default(),
    };

    let ttl_hours = i64::from(match event.batas_bayar_jam {
        12 => 12,
        48 => 48,
        _ => 24,
    });

    let input = FullRegistrationInput {
        event_id: event.id,
        category_id: category.id,
        idempotency_key: values.idempotency_key.clone(),
        nama: values.nama.clone(),
        email: values.email.clone(),
        whatsapp: values.whatsapp.clone(),
        asal_instansi: values.asal_instansi.clone(),
        nama_tim: form.nama_tim.clone(),
        members: form
            .members
            .iter()
            .map(|m| TeamMemberInput {
                nama: m.nama.clone(),
                email: m.email.clone(),
                whatsapp: m.whatsapp.clone(),
            })
            .collect(),
        answers_text,
        answers_multi,
        answers_files,
        persetujuan_data: values.persetujuan_data,
        di_bawah_umur: values.di_bawah_umur,
        persetujuan_wali: values.persetujuan_wali,
        nama_wali: form.nama_wali.clone(),
        ttl_minutes: ttl_hours * 60,
        authenticated_participant_id,
    };

    match reserve_seat_full(input).await {
        Ok(res) => {
            let tok = res
                .registration
                .status_token
                .unwrap_or_else(|| res.registration.id.to_string());
            Ok(Response::new("")
                .with_status(StatusCode::SEE_OTHER)
                .with_header(header::LOCATION, format!("/status/{tok}")))
        }
        Err(FullRegisterError::Validation(errs)) => {
            let gen_msg = if fields.iter().any(|f| f.jenis == "unggah_berkas") {
                "Periksa kembali kolom yang ditandai merah di bawah. Jika ada berkas persyaratan, silakan pilih ulang berkasnya sebelum mengirim lagi."
            } else {
                "Periksa kembali kolom yang ditandai merah di bawah."
            };
            let html = render_daftar_page(
                &event,
                &organizer_raw,
                logo_tok.as_deref(),
                &category,
                active_wave.as_ref(),
                &fields,
                &values,
                &errs,
                Some(gen_msg),
                email_locked,
            );
            Ok(Response::new(html)
                .with_status(StatusCode::UNPROCESSABLE_ENTITY)
                .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                .with_header(header::CACHE_CONTROL, "private, no-store"))
        }
        Err(FullRegisterError::QuotaFull) => {
            let html = render_daftar_page(
                &event,
                &organizer_raw,
                logo_tok.as_deref(),
                &category,
                active_wave.as_ref(),
                &fields,
                &values,
                &BTreeMap::new(),
                Some("Kuota kategori ini sudah penuh."),
                email_locked,
            );
            Ok(Response::new(html)
                .with_status(StatusCode::CONFLICT)
                .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
        }
        Err(FullRegisterError::RegistrationClosed) => {
            let html = render_daftar_page(
                &event,
                &organizer_raw,
                logo_tok.as_deref(),
                &category,
                active_wave.as_ref(),
                &fields,
                &values,
                &BTreeMap::new(),
                Some("Pendaftaran untuk kategori ini sedang ditutup."),
                email_locked,
            );
            Ok(Response::new(html)
                .with_status(StatusCode::CONFLICT)
                .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
        }
        Err(FullRegisterError::IdempotencyConflict) => {
            let html = render_daftar_page(
                &event,
                &organizer_raw,
                logo_tok.as_deref(),
                &category,
                active_wave.as_ref(),
                &fields,
                &values,
                &BTreeMap::new(),
                Some("Kunci formulir sudah dipakai untuk kategori berbeda. Muat ulang halaman."),
                email_locked,
            );
            Ok(Response::new(html)
                .with_status(StatusCode::CONFLICT)
                .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
        }
        Err(FullRegisterError::NotFound) => Err(laravel::abort(404)),
        Err(FullRegisterError::Database(msg)) => Err(laravel::Error::msg(msg)),
    }
}
