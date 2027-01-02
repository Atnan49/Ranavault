use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{HeaderMap, Json, Response, StatusCode, header};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::events::{compute_event_phase, load_org_event};
use crate::actions::media::{ext_for_mime, sanitize_file_stem};
use crate::actions::payments::{
    PaymentActionError, approve_registration, cancel_registration, reject_registration,
};
use crate::actions::registrations::format_wib_timestamp;
use crate::http::middleware::current_active_org;
use crate::models::{
    Category, OrgRole, Payment, Registration, RegistrationAnswer, Submission, Team, TeamMember,
    User,
};

const PAGE_SIZE: i64 = 20;

#[laravel::input]
#[validate(authenticated)]
pub struct RejectPaymentRequest {
    #[serde(default)]
    pub alasan_tolak: String,
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (
                    (bytes[i + 1] as char).to_digit(16),
                    (bytes[i + 2] as char).to_digit(16),
                ) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_value(request: &Request, key: &str) -> Option<String> {
    let q = request.uri().query()?;
    q.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            Some(percent_decode(v))
        } else {
            None
        }
    })
}

fn map_payment_err(is_inertia: bool, err: PaymentActionError) -> laravel::Result<Response> {
    match err {
        PaymentActionError::NotFound => Err(laravel::abort(404)),
        PaymentActionError::Validation(field, msg) => {
            if is_inertia {
                let errors = InvalidInput::new().with(field, msg);
                Ok(Redirect::back().with_errors(errors).into_response())
            } else {
                Ok(Response::new(Json(json!({
                    "message": msg,
                    "errors": { field: [msg] }
                })))
                .with_status(StatusCode::UNPROCESSABLE_ENTITY))
            }
        }
        PaymentActionError::Conflict(msg) => {
            if is_inertia {
                Ok(Redirect::back().with("error", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        PaymentActionError::Database(msg) => Err(laravel::Error::msg(msg)),
    }
}

pub async fn count_pending_verifications(event_id: u64) -> laravel::Result<i64> {
    let eid = event_id as i64;
    let row = db::query!(
        "SELECT COUNT(*) AS cnt FROM registrations WHERE event_id = {eid} AND status = 'menunggu_verifikasi'"
    )
    .select_one()
    .await?;
    Ok(row.and_then(|r| r.try_get::<i64>("cnt").ok()).unwrap_or(0))
}

pub async fn index(
    Params(event_id): Params<u64>,
    request: Request,
) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let eid = event.id as i64;

    let q_raw = query_value(&request, "q").unwrap_or_default();
    let q_trim = q_raw.trim().to_owned();
    let q_pattern = format!("%{q_trim}%");
    let status_filter = query_value(&request, "status")
        .unwrap_or_else(|| "semua".to_owned())
        .trim()
        .to_ascii_lowercase();
    let category_filter = query_value(&request, "category_id")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let page = query_value(&request, "page")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(1)
        .clamp(1, 100_000);
    let offset = (page - 1).saturating_mul(PAGE_SIZE);

    let status_rows = db::query!(
        "SELECT status, COUNT(*) AS cnt FROM registrations WHERE event_id = {eid} GROUP BY status"
    )
    .select()
    .await?;
    let mut c_all = 0i64;
    let mut c_pending = 0i64;
    let mut c_paid = 0i64;
    let mut c_unpaid = 0i64;
    let mut c_rejected = 0i64;
    let mut c_closed = 0i64;
    for sr in &status_rows {
        let st: String = sr.try_get("status")?;
        let cnt: i64 = sr.try_get("cnt")?;
        c_all += cnt;
        match st.as_str() {
            "menunggu_verifikasi" => c_pending += cnt,
            "lunas" => c_paid += cnt,
            "menunggu_bayar" => c_unpaid += cnt,
            "ditolak" => c_rejected += cnt,
            "kedaluwarsa" | "dibatalkan" => c_closed += cnt,
            _ => {}
        }
    }

    let status_param = match status_filter.as_str() {
        "menunggu_verifikasi" | "lunas" | "menunggu_bayar" | "ditolak" | "kedaluwarsa"
        | "dibatalkan" | "arsip" => status_filter.as_str(),
        _ => "semua",
    };

    let total_row = db::query!(
        "SELECT COUNT(*) AS cnt
         FROM registrations r
         LEFT JOIN teams tm ON tm.registration_id = r.id
         WHERE r.event_id = {eid}
           AND ({status_param} = 'semua'
                OR ({status_param} = 'arsip' AND r.status IN ('kedaluwarsa', 'dibatalkan'))
                OR r.status = {status_param})
           AND ({category_filter} = 0 OR r.category_id = {category_filter})
           AND ({q_trim} = ''
                OR r.nama ILIKE {q_pattern}
                OR r.email ILIKE {q_pattern}
                OR COALESCE(r.nomor_pendaftaran, '') ILIKE {q_pattern}
                OR COALESCE(tm.nama_tim, '') ILIKE {q_pattern})"
    )
    .select_one()
    .await?;
    let total_filtered = total_row
        .and_then(|r| r.try_get::<i64>("cnt").ok())
        .unwrap_or(0);

    let rows = db::query!(
        "SELECT r.id, r.nomor_pendaftaran, r.nama, r.email, r.status,
                r.harga_saat_daftar, r.kode_unik, r.created_at,
                c.nama AS category_name,
                tm.nama_tim,
                CASE WHEN tm.id IS NOT NULL THEN (SELECT COUNT(*) FROM team_members m WHERE m.team_id = tm.id) ELSE 1 END AS member_count
         FROM registrations r
         INNER JOIN categories c ON c.id = r.category_id
         LEFT JOIN teams tm ON tm.registration_id = r.id
         WHERE r.event_id = {eid}
           AND ({status_param} = 'semua'
                OR ({status_param} = 'arsip' AND r.status IN ('kedaluwarsa', 'dibatalkan'))
                OR r.status = {status_param})
           AND ({category_filter} = 0 OR r.category_id = {category_filter})
           AND ({q_trim} = ''
                OR r.nama ILIKE {q_pattern}
                OR r.email ILIKE {q_pattern}
                OR COALESCE(r.nomor_pendaftaran, '') ILIKE {q_pattern}
                OR COALESCE(tm.nama_tim, '') ILIKE {q_pattern})
         ORDER BY CASE WHEN r.status = 'menunggu_verifikasi' THEN 0 ELSE 1 END, r.created_at DESC, r.id DESC
         LIMIT {PAGE_SIZE} OFFSET {offset}"
    )
    .select()
    .await?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let nomor: Option<String> = row.try_get("nomor_pendaftaran")?;
        let nama: String = row.try_get("nama")?;
        let email: String = row.try_get("email")?;
        let status: String = row.try_get("status")?;
        let harga: i32 = row.try_get("harga_saat_daftar")?;
        let kode_unik: i32 = row.try_get("kode_unik")?;
        let created_at: laravel::time::Timestamp = row.try_get("created_at")?;
        let category_name: String = row.try_get("category_name")?;
        let nama_tim: Option<String> = row.try_get("nama_tim")?;
        let member_count: i64 = row.try_get("member_count")?;

        items.push(json!({
            "id": id as u64,
            "nomor_pendaftaran": nomor.unwrap_or_else(|| format!("#{id}")),
            "display_name": nama_tim.clone().unwrap_or_else(|| nama.clone()),
            "is_team": nama_tim.is_some(),
            "nama": nama,
            "email": email,
            "category_name": category_name,
            "member_count": member_count,
            "total_amount": harga + kode_unik,
            "status": status,
            "created_at_wib": format_wib_timestamp(created_at),
        }));
    }

    let categories = Category::query()
        .filter(Category::event_id.eq(event.id) & Category::diarsipkan_pada.is_null())
        .order_by(Category::id.asc())
        .get()
        .await?;
    let cat_options: Vec<Value> = categories
        .into_iter()
        .map(|c| json!({ "id": c.id, "nama": c.nama }))
        .collect();

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let phase = compute_event_phase(&event, laravel::now().timestamp());
    let total_pages = ((total_filtered + PAGE_SIZE - 1) / PAGE_SIZE).max(1);

    Ok(inertia::render(
        "Dashboard/Event/Peserta",
        props! {
            "event" => json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "jenis": event.jenis,
                "status": event.status,
                "phase": phase.as_str(),
            }),
            "participants" => items,
            "categories" => cat_options,
            "counts" => json!({
                "semua": c_all,
                "menunggu_verifikasi": c_pending,
                "lunas": c_paid,
                "menunggu_bayar": c_unpaid,
                "ditolak": c_rejected,
                "arsip": c_closed,
            }),
            "filters" => json!({
                "q": q_trim,
                "status": status_param,
                "category_id": if category_filter > 0 { Some(category_filter as u64) } else { None },
            }),
            "pagination" => json!({
                "page": page,
                "total_pages": total_pages,
                "total": total_filtered,
                "per_page": PAGE_SIZE,
            }),
            "pendingVerificationCount" => c_pending,
            "portalBase" => portal_base,
            "portalScheme" => crate::http::handlers::portal::portal_scheme(),
        },
    ))
}

pub async fn show(Params((event_id, reg_id)): Params<(u64, u64)>) -> laravel::Result<Page> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let reg = Registration::first_where(
        Registration::id.eq(reg_id) & Registration::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;

    let category = Category::find(reg.category_id).await?;
    let team = Team::first_where(Team::registration_id.eq(reg.id)).await?;
    let members = if let Some(ref t) = team {
        TeamMember::query()
            .filter(TeamMember::team_id.eq(t.id))
            .order_by(TeamMember::urutan.asc())
            .order_by(TeamMember::id.asc())
            .get()
            .await?
            .into_iter()
            .map(|m| {
                json!({
                    "id": m.id,
                    "nama": m.nama,
                    "email": m.email,
                    "whatsapp": m.whatsapp,
                    "peran": m.peran,
                })
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    let rid = reg.id as i64;
    let ans_rows = db::query!(
        "SELECT ra.id, ra.form_field_id, ff.label, ff.jenis, ra.nilai_teks, ra.nilai_json,
                ra.berkas_path, ra.berkas_nama_asli, ra.berkas_mime, ra.berkas_ukuran
         FROM registration_answers ra
         INNER JOIN form_fields ff ON ff.id = ra.form_field_id
         WHERE ra.registration_id = {rid}
         ORDER BY ff.urutan ASC, ra.id ASC"
    )
    .select()
    .await?;

    let mut answers_json = Vec::new();
    let mut files_json = Vec::new();
    for ar in ans_rows {
        let aid: i64 = ar.try_get("id")?;
        let label: String = ar.try_get("label")?;
        let jenis: String = ar.try_get("jenis")?;
        let berkas_path: Option<String> = ar.try_get("berkas_path")?;
        if berkas_path.is_some() {
            let fname: Option<String> = ar.try_get("berkas_nama_asli")?;
            let fmime: Option<String> = ar.try_get("berkas_mime")?;
            let fsize: Option<i64> = ar.try_get("berkas_ukuran")?;
            files_json.push(json!({
                "id": aid as u64,
                "label": label,
                "original_name": fname.unwrap_or_else(|| "berkas".to_owned()),
                "mime_type": fmime.unwrap_or_default(),
                "size_bytes": fsize.unwrap_or(0),
            }));
        } else {
            let nt: Option<String> = ar.try_get("nilai_teks")?;
            let nj: Option<Value> = ar.try_get("nilai_json")?;
            let val_text = if let Some(arr) = nj.and_then(|v| v.as_array().cloned()) {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                nt.unwrap_or_default()
            };
            answers_json.push(json!({
                "id": aid as u64,
                "label": label,
                "jenis": jenis,
                "value": val_text,
            }));
        }
    }

    let payments = Payment::query()
        .filter(Payment::registration_id.eq(reg.id))
        .order_by(Payment::id.desc())
        .get()
        .await?;
    let payments_json: Vec<Value> = payments
        .into_iter()
        .map(|p| {
            let is_image = p.mime_type.starts_with("image/");
            json!({
                "id": p.id,
                "mime_type": p.mime_type,
                "metode": p.metode,
                "jumlah": p.jumlah,
                "status": p.status,
                "alasan_tolak": p.alasan_tolak,
                "has_file": !p.berkas_bukti.is_empty(),
                "is_image": is_image,
                "created_at_wib": format_wib_timestamp(p.created_at),
                "diperiksa_pada_wib": p.diperiksa_pada.map(format_wib_timestamp),
            })
        })
        .collect();

    let oid = active.id as i64;
    let log_rows = db::query!(
        "SELECT id, aksi, ringkasan, created_at FROM activity_logs
         WHERE organization_id = {oid} AND objek_tipe = 'registration' AND objek_id = {rid}
         ORDER BY created_at DESC, id DESC LIMIT 30"
    )
    .select()
    .await?;
    let mut history_json = Vec::with_capacity(log_rows.len());
    for lr in log_rows {
        let lid: i64 = lr.try_get("id")?;
        let aksi: String = lr.try_get("aksi")?;
        let ringkasan: String = lr.try_get("ringkasan")?;
        let ts: laravel::time::Timestamp = lr.try_get("created_at")?;
        history_json.push(json!({
            "id": lid as u64,
            "aksi": aksi,
            "ringkasan": ringkasan,
            "created_at_wib": format_wib_timestamp(ts),
        }));
    }

    let pending_count = count_pending_verifications(event.id).await?;
    let submission = Submission::first_where(
        Submission::registration_id.eq(reg.id) & Submission::event_id.eq(event.id),
    )
    .await?
    .map(|s| {
        let has_file = s.berkas_path.as_deref().is_some_and(|p| !p.is_empty());
        json!({
            "id": s.id,
            "judul": s.judul,
            "deskripsi": s.deskripsi,
            "tautan_eksternal": s.tautan_eksternal,
            "has_file": has_file,
            "original_name": s.berkas_nama_asli,
            "mime_type": s.berkas_mime,
            "size_bytes": s.berkas_ukuran.unwrap_or(0),
            "dikumpulkan_pada_wib": s.dikumpulkan_pada.map(format_wib_timestamp),
            "dikunci_pada_wib": s.dikunci_pada.map(format_wib_timestamp),
        })
    });
    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let phase = compute_event_phase(&event, laravel::now().timestamp());
    let is_blocked = event.status == "diblokir";
    let can_verify = !is_blocked && reg.status == "menunggu_verifikasi";
    let can_cancel = !is_blocked
        && reg.status == "menunggu_bayar"
        && matches!(active.role, OrgRole::Pemilik | OrgRole::AdminEvent);

    Ok(inertia::render(
        "Dashboard/Event/PesertaDetail",
        props! {
            "event" => json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "jenis": event.jenis,
                "status": event.status,
                "phase": phase.as_str(),
            }),
            "registration" => json!({
                "id": reg.id,
                "nomor_pendaftaran": reg.nomor_pendaftaran.unwrap_or_else(|| format!("#{}", reg.id)),
                "nama": reg.nama,
                "email": reg.email,
                "whatsapp": reg.whatsapp,
                "asal_instansi": reg.asal_instansi,
                "status": reg.status,
                "harga_saat_daftar": reg.harga_saat_daftar,
                "kode_unik": reg.kode_unik,
                "total_amount": reg.harga_saat_daftar + reg.kode_unik,
                "persetujuan_data": reg.persetujuan_data,
                "di_bawah_umur": reg.di_bawah_umur,
                "persetujuan_wali": reg.persetujuan_wali,
                "nama_wali": reg.nama_wali,
                "created_at_wib": format_wib_timestamp(reg.created_at),
                "kedaluwarsa_wib": format_wib_timestamp(reg.kedaluwarsa_pada),
            }),
            "category" => category.map(|c| json!({
                "id": c.id,
                "nama": c.nama,
                "jenis": c.jenis,
            })),
            "team" => team.map(|t| json!({
                "id": t.id,
                "nama_tim": t.nama_tim,
                "asal_instansi": t.asal_instansi,
            })),
            "members" => members,
            "answers" => answers_json,
            "files" => files_json,
            "payments" => payments_json,
            "submission" => submission,
            "history" => history_json,
            "canVerify" => can_verify,
            "canCancel" => can_cancel,
            "pendingVerificationCount" => pending_count,
            "portalBase" => portal_base,
            "portalScheme" => crate::http::handlers::portal::portal_scheme(),
        },
    ))
}

pub async fn approve(
    Authenticated(user): Authenticated<User>,
    Params((event_id, reg_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    match approve_registration(active.id, event_id, reg_id, user.id).await {
        Ok(_) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", "Pembayaran disetujui. Pendaftaran kini berstatus lunas.")
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({ "status": "lunas" }))))
            }
        }
        Err(err) => map_payment_err(is_inertia, err),
    }
}

pub async fn reject(
    Authenticated(user): Authenticated<User>,
    Params((event_id, reg_id)): Params<(u64, u64)>,
    headers: HeaderMap,
    Valid(input): Valid<RejectPaymentRequest>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    match reject_registration(active.id, event_id, reg_id, user.id, &input.alasan_tolak).await {
        Ok(_) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", "Pembayaran ditolak dan kuota kategori telah dilepas kembali.")
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({ "status": "ditolak" }))))
            }
        }
        Err(err) => map_payment_err(is_inertia, err),
    }
}

pub async fn cancel(
    Authenticated(user): Authenticated<User>,
    Params((event_id, reg_id)): Params<(u64, u64)>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let is_inertia = headers.contains_key("x-inertia");
    match cancel_registration(active.id, event_id, reg_id, user.id).await {
        Ok(_) => {
            if is_inertia {
                Ok(Redirect::back()
                    .with("status", "Pendaftaran dibatalkan dan kuota dilepas kembali.")
                    .into_response())
            } else {
                Ok(Response::new(Json(json!({ "status": "dibatalkan" }))))
            }
        }
        Err(err) => map_payment_err(is_inertia, err),
    }
}

pub async fn download_answer_file(
    Params((event_id, reg_id, answer_id)): Params<(u64, u64, u64)>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let reg = Registration::first_where(
        Registration::id.eq(reg_id) & Registration::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;
    let ans = RegistrationAnswer::first_where(
        RegistrationAnswer::id.eq(answer_id) & RegistrationAnswer::registration_id.eq(reg.id),
    )
    .await?
    .or_abort(404)?;

    let path = ans.berkas_path.or_abort(404)?;
    let mime = ans
        .berkas_mime
        .unwrap_or_else(|| "application/octet-stream".to_owned());
    let orig = ans.berkas_nama_asli.unwrap_or_else(|| "berkas".to_owned());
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
        .with_header(header::CACHE_CONTROL, "private, no-store"))
}

pub async fn download_payment_proof(
    Params((event_id, reg_id, payment_id)): Params<(u64, u64, u64)>,
    request: Request,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let reg = Registration::first_where(
        Registration::id.eq(reg_id) & Registration::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;
    let pay = Payment::first_where(
        Payment::id.eq(payment_id) & Payment::registration_id.eq(reg.id),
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
    let want_inline = query_value(&request, "inline").as_deref() == Some("1");
    let is_safe_image = matches!(
        pay.mime_type.as_str(),
        "image/png" | "image/jpeg" | "image/webp"
    );
    let disposition = if want_inline && is_safe_image {
        format!("inline; filename=\"{filename}\"")
    } else {
        format!("attachment; filename=\"{filename}\"")
    };

    Ok(Response::new(bytes.to_vec())
        .with_header(header::CONTENT_TYPE, pay.mime_type)
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .with_header(header::CONTENT_DISPOSITION, disposition)
        .with_header(header::CACHE_CONTROL, "private, no-store"))
}

pub async fn download_submission_file(
    Params((event_id, reg_id, submission_id)): Params<(u64, u64, u64)>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let event = load_org_event(active.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))?;
    let reg = Registration::first_where(
        Registration::id.eq(reg_id) & Registration::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;
    let sub = Submission::first_where(
        Submission::id.eq(submission_id)
            & Submission::registration_id.eq(reg.id)
            & Submission::event_id.eq(event.id),
    )
    .await?
    .or_abort(404)?;

    let path = sub.berkas_path.or_abort(404)?;
    if path.trim().is_empty() {
        return Err(laravel::abort(404));
    }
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
