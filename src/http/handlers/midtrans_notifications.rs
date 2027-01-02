use laravel::http::{Json, Response, StatusCode};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::midtrans::StatusTransaksi;
use crate::actions::orders::{OrderError, terapkan_status};
use crate::config::Midtrans;

fn balas(status: StatusCode, pesan: &str) -> Response {
    Response::new(Json(json!({ "message": pesan }))).with_status(status)
}

pub async fn store(request: Request) -> laravel::Result<Response> {
    let body: Value = request.json()?;
    let Ok(kabar) = serde_json::from_value::<StatusTransaksi>(body) else {
        return Ok(balas(StatusCode::BAD_REQUEST, "Notifikasi tidak lengkap."));
    };
    let config = laravel::config().section::<Midtrans>().clone();
    let Some(server_key) = config.server_key() else {
        return Ok(balas(StatusCode::SERVICE_UNAVAILABLE, "Pembayaran belum aktif."));
    };
    if !kabar.signature_valid(server_key) {
        return Ok(balas(StatusCode::FORBIDDEN, "Tanda tangan tidak valid."));
    }

    match terapkan_status(&kabar).await {
        Ok(()) => Ok(balas(StatusCode::OK, "OK")),
        // Signed test notifications from the Midtrans dashboard name orders we never created...
        Err(OrderError::NotFound) => Ok(balas(StatusCode::OK, "Order tidak dikenal, diabaikan.")),
        Err(OrderError::JumlahBeda) => {
            tracing::error!(kode = kabar.order_id, "Midtrans amount mismatch");
            Ok(balas(StatusCode::BAD_REQUEST, "Jumlah tidak cocok."))
        }
        Err(OrderError::Internal(err)) => Err(err),
        Err(err) => Err(laravel::Error::msg(format!("{err:?}"))),
    }
}
