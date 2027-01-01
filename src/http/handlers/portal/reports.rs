use laravel::db;
use laravel::http::{Json, Response, StatusCode, header};
use laravel::prelude::*;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::resolve_portal_event;

#[laravel::input]
#[validate(anyone)]
pub struct EventReportInput {
    #[validate(required, max_length(60))]
    pub kategori_alasan: String,
    #[validate(required, max_length(1000))]
    pub alasan: String,
    pub pelapor_email: Option<String>,
}

fn hash_ip(ip: &str) -> String {
    let salt = std::env::var("APP_KEY").unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(ip.as_bytes());
    hex::encode(hasher.finalize())
}

pub async fn store(
    Params(subdomain): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let (event, _phase) = resolve_portal_event(&subdomain).await?;
    let is_json = request
        .header("content-type")
        .is_some_and(|v| v.contains("application/json"))
        || request
            .header("accept")
            .is_some_and(|v| v.contains("application/json"));

    let ip_raw = request
        .header("x-forwarded-for")
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_owned();
    let ip_hash = hash_ip(&ip_raw);

    let input: EventReportInput = match request.validate().await {
        Ok(val) => val,
        Err(err) => {
            if is_json {
                return Ok(Response::new(Json(json!({
                    "message": "Isi kategori dan penjelasan laporan terlebih dahulu.",
                    "errors": err.to_string()
                })))
                .with_status(StatusCode::UNPROCESSABLE_ENTITY));
            }
            return Ok(Response::new(
                r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Laporan tidak lengkap</title></head><body style="font-family:system-ui,sans-serif;max-width:560px;margin:48px auto;padding:0 20px;"><h1>Laporan belum lengkap</h1><p>Pilih kategori dan tuliskan penjelasan laporan.</p><p><a href="/">Kembali ke halaman event</a></p></body></html>"#,
            )
            .with_status(StatusCode::UNPROCESSABLE_ENTITY)
            .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"));
        }
    };

    let kategori = match input.kategori_alasan.trim().to_ascii_lowercase().as_str() {
        "penipuan" => "penipuan",
        "penyamaran" => "penyamaran",
        "konten_terlarang" | "konten" => "konten_terlarang",
        _ => "lainnya",
    };
    let alasan = input.alasan.trim().chars().take(1000).collect::<String>();
    let pelapor_email = input
        .pelapor_email
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 255
                && s.contains('@')
                && s.split('@').count() == 2
        });

    let eid = event.id as i64;
    let now = laravel::now();
    db::query!(
        "INSERT INTO event_reports (event_id, kategori_alasan, alasan, pelapor_email, ip_hash, status, created_at) VALUES ({eid}, {kategori}, {alasan}, {pelapor_email}, {ip_hash}, 'baru', {now})"
    )
    .statement()
    .await?;

    if is_json {
        Ok(Response::new(Json(json!({
            "message": "Terima kasih. Laporan Anda sudah dicatat untuk ditinjau."
        })))
        .with_status(StatusCode::CREATED))
    } else {
        Ok(Response::new(
            r#"<!DOCTYPE html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Laporan diterima</title></head><body style="font-family:system-ui,sans-serif;max-width:560px;margin:48px auto;padding:0 20px;line-height:1.6;"><h1>Terima kasih</h1><p>Laporan Anda sudah dicatat untuk ditinjau oleh tim Ranavault.</p><p><a href="/">Kembali ke halaman event</a></p></body></html>"#,
        )
        .with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
    }
}
