use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use subtle::ConstantTimeEq;

use crate::actions::events::wib_offset;
use crate::config::Midtrans;
use crate::models::{Order, Paket, User};

pub const MASA_BAYAR_JAM: i64 = 24;

/// A Midtrans webhook notification or Status API reply.
#[derive(Debug, Clone, Deserialize)]
pub struct StatusTransaksi {
    pub order_id: String,
    pub status_code: String,
    pub gross_amount: String,
    pub transaction_status: String,
    pub fraud_status: Option<String>,
    pub transaction_id: Option<String>,
    pub payment_type: Option<String>,
    pub signature_key: Option<String>,
}

impl StatusTransaksi {
    pub fn signature_valid(&self, server_key: &str) -> bool {
        let expected = signature(&self.order_id, &self.status_code, &self.gross_amount, server_key);
        self.signature_key
            .as_deref()
            .is_some_and(|given| bool::from(given.as_bytes().ct_eq(expected.as_bytes())))
    }

    pub fn jumlah_sama(&self, jumlah: i32) -> bool {
        let (rupiah, sen) = self.gross_amount.split_once('.').unwrap_or((&self.gross_amount, ""));
        rupiah.parse() == Ok(jumlah) && sen.chars().all(|c| c == '0')
    }
}

pub fn signature(order_id: &str, status_code: &str, gross_amount: &str, server_key: &str) -> String {
    hex::encode(Sha512::digest(format!(
        "{order_id}{status_code}{gross_amount}{server_key}"
    )))
}

fn request(server_key: &str) -> PendingRequest {
    client::base_url("")
        .basic_auth(server_key, "")
        .accept_json()
        .timeout(15.seconds())
}

/// Open a Snap payment page for an order and return its URL.
pub async fn buat_halaman_bayar(
    config: &Midtrans,
    server_key: &str,
    order: &Order,
    paket: Paket,
    pembeli: &User,
    finish_url: &str,
) -> laravel::Result<String> {
    let mulai = wib_offset()
        .to_datetime(laravel::now().timestamp())
        .strftime("%Y-%m-%d %H:%M:%S +0700")
        .to_string();
    let response = request(server_key)
        .post(config.snap_url())
        .json(json!({
            "transaction_details": { "order_id": order.kode, "gross_amount": order.jumlah },
            "item_details": [{
                "id": paket.as_str(),
                "name": format!("Ranavault {}", paket.label()),
                "price": order.jumlah,
                "quantity": 1,
            }],
            "customer_details": { "first_name": pembeli.name, "email": pembeli.email },
            "callbacks": { "finish": finish_url },
            "expiry": { "start_time": mulai, "unit": "hour", "duration": MASA_BAYAR_JAM },
        }))
        .await?;
    let status = response.status();
    if !response.successful() {
        return Err(laravel::Error::msg(format!(
            "Midtrans Snap menolak order {}: HTTP {status} {}",
            order.kode,
            response.text()
        )));
    }

    let body: Value = response.json()?;
    body["redirect_url"]
        .as_str()
        .filter(|url| url.starts_with("https://"))
        .map(str::to_owned)
        .ok_or_else(|| laravel::Error::msg("Midtrans Snap tidak mengembalikan redirect_url"))
}

/// Ask Midtrans for the latest status, or `None` when no payment method was chosen yet.
pub async fn ambil_status(config: &Midtrans, server_key: &str, kode: &str) -> laravel::Result<Option<StatusTransaksi>> {
    let response = request(server_key)
        .get(format!("{}/v2/{kode}/status", config.api_url()))
        .await?;
    if response.status() == 404 {
        return Ok(None);
    }
    if !response.successful() {
        return Err(laravel::Error::msg(format!(
            "Midtrans Status API gagal untuk {kode}: HTTP {}",
            response.status()
        )));
    }

    // Midtrans reports an unknown order as HTTP 200 with status_code 404 in the body...
    let body: Value = response.json()?;
    if body["status_code"] == "404" {
        return Ok(None);
    }
    Ok(Some(serde_json::from_value(body)?))
}
