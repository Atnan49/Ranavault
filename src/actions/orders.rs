use laravel::db::{self, Transaction};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::actions::events::publish_event;
use crate::actions::midtrans::{self, MASA_BAYAR_JAM, StatusTransaksi};
use crate::config::Midtrans;
use crate::models::{Event, Order, Paket, User};

pub const KUOTA_GRATIS: i64 = 200;

#[derive(Debug)]
pub enum OrderError {
    NotFound,
    BelumAktif,
    Conflict(String),
    JumlahBeda,
    Gateway(String),
    Internal(laravel::Error),
}

impl From<laravel::Error> for OrderError {
    fn from(err: laravel::Error) -> Self {
        Self::Internal(err)
    }
}

/// Explain why the categories of an event don't fit the free package, naming the field at fault.
pub fn alasan_berbayar(ada_tim: bool, total_kuota: i64) -> Option<(&'static str, &'static str)> {
    if ada_tim {
        Some((
            "jenis",
            "Pendaftaran tim memerlukan paket berbayar. Buka tab Paket untuk membelinya.",
        ))
    } else if total_kuota > KUOTA_GRATIS {
        Some((
            "kuota",
            "Paket Gratis menampung hingga 200 peserta per event. Buka tab Paket untuk menambah kapasitas.",
        ))
    } else {
        None
    }
}

/// Total up the active categories of an event, leaving out one that is about to be replaced.
pub async fn isi_kategori(
    tx: &mut Transaction<'_>,
    event_id: i64,
    kecuali: Option<i64>,
) -> laravel::Result<(bool, i64)> {
    let kecuali = kecuali.unwrap_or(0);
    let row = db::query!(
        tx,
        "SELECT COALESCE(BOOL_OR(jenis = 'tim'), FALSE) AS ada_tim, COALESCE(SUM(kuota), 0)::bigint AS total FROM categories WHERE event_id = {event_id} AND diarsipkan_pada IS NULL AND id <> {kecuali}"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("category summary returned no row"))?;
    Ok((row.try_get("ada_tim")?, row.try_get("total")?))
}

/// Find the paid package that covers an event, counting only orders from the active Midtrans mode.
pub async fn paket_aktif(tx: &mut Transaction<'_>, org_id: i64, event_id: i64) -> laravel::Result<Option<Paket>> {
    let now = laravel::now();
    let is_production = laravel::config().section::<Midtrans>().is_production;
    let row = db::query!(
        tx,
        "SELECT paket FROM orders WHERE organization_id = {org_id} AND status = 'lunas' AND is_production = {is_production} AND ((paket = 'per_event' AND event_id = {event_id}) OR (paket = 'tahunan' AND berlaku_sampai > {now})) ORDER BY paket DESC LIMIT 1"
    )
    .select_one()
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let paket: String = row.try_get("paket")?;
    Ok(Paket::parse(&paket))
}

/// Start buying a package and return the Midtrans payment page to send the buyer to.
pub async fn beli_paket(org_id: u64, event_id: u64, pembeli: &User, paket: Paket) -> Result<String, OrderError> {
    let config = laravel::config().section::<Midtrans>().clone();
    let server_key = config.server_key().ok_or(OrderError::BelumAktif)?;
    let oid = org_id as i64;
    let eid = event_id as i64;
    let uid = pembeli.id as i64;
    let slug = paket.as_str();
    let jumlah = paket.harga();
    let is_production = config.is_production;
    let kode = format!("RV-{org_id}-{}", laravel::str::random(20));
    let now = laravel::now();
    let kedaluwarsa = now.clone() + MASA_BAYAR_JAM.hours();
    let baru_saja = now.clone() - 1.minutes();

    let hasil = db::transaction(async |tx| {
        // Locking the organization keeps a double click from opening two payments...
        db::query!(
            tx,
            "SELECT id FROM organizations WHERE id = {oid} FOR NO KEY UPDATE"
        )
        .select_one()
        .await?;
        let Some(event) = db::query!(
            tx,
            "SELECT status, paket FROM events WHERE id = {eid} AND organization_id = {oid} FOR SHARE"
        )
        .select_one()
        .await?
        else {
            return Ok(Err(OrderError::NotFound));
        };
        let status: String = event.try_get("status")?;
        let paket_event: String = event.try_get("paket")?;
        if matches!(status.as_str(), "selesai" | "diblokir") {
            return Ok(Err(OrderError::Conflict(
                "Event yang sudah selesai atau diblokir tidak memerlukan paket baru.".to_owned(),
            )));
        }
        if paket_event != "gratis" || paket_aktif(tx, oid, eid).await?.is_some() {
            return Ok(Err(OrderError::Conflict(
                "Event ini sudah memiliki paket aktif.".to_owned(),
            )));
        }

        let pending = db::query!(
            tx,
            "SELECT bayar_url, created_at > {baru_saja} AS baru FROM orders WHERE organization_id = {oid} AND paket = {slug} AND (paket = 'tahunan' OR event_id = {eid}) AND status = 'menunggu' AND is_production = {is_production} AND kedaluwarsa_pada > {now} ORDER BY id DESC LIMIT 1"
        )
        .select_one()
        .await?;
        if let Some(row) = pending {
            let url: Option<String> = row.try_get("bayar_url")?;
            let baru: bool = row.try_get("baru")?;
            if let Some(url) = url {
                return Ok(Ok((url, None)));
            }
            if baru {
                return Ok(Err(OrderError::Conflict(
                    "Halaman pembayaran sedang disiapkan. Coba lagi sebentar lagi.".to_owned(),
                )));
            }
        }

        let row = db::query!(
            tx,
            "INSERT INTO orders (organization_id, event_id, created_by_user_id, kode, paket, jumlah, status, is_production, kedaluwarsa_pada, created_at, updated_at) VALUES ({oid}, {eid}, {uid}, {kode}, {slug}, {jumlah}, 'menunggu', {is_production}, {kedaluwarsa}, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("order insert returned no id"))?;
        let id: i64 = row.try_get("id")?;
        record_activity_tx(
            tx,
            Some(org_id),
            Some(pembeli.id),
            "order.created",
            "order",
            Some(id as u64),
            &format!("Pembayaran {} dibuat", paket.label()),
            json!({ "kode": kode, "jumlah": jumlah }),
        )
        .await?;

        Ok::<_, laravel::Error>(Ok((String::new(), Some(id))))
    })
    .await?;

    let (url, order_id) = hasil?;
    let Some(order_id) = order_id else {
        return Ok(url);
    };
    let order = Order::find(order_id as u64).await?.ok_or(OrderError::NotFound)?;

    let finish_url = laravel::url::to(&format!("/dashboard/event/{event_id}/paket"));
    let halaman = midtrans::buat_halaman_bayar(&config, server_key, &order, paket, pembeli, &finish_url).await;
    let now = laravel::now();
    match halaman {
        Ok(url) => {
            db::query!("UPDATE orders SET bayar_url = {url}, updated_at = {now} WHERE id = {order_id}")
                .update()
                .await?;
            Ok(url)
        }
        Err(err) => {
            db::query!(
                "UPDATE orders SET status = 'gagal', updated_at = {now} WHERE id = {order_id} AND status = 'menunggu'"
            )
            .update()
            .await?;
            Err(OrderError::Gateway(err.to_string()))
        }
    }
}

fn status_baru(lama: &str, kabar: &StatusTransaksi) -> Option<&'static str> {
    let aman = matches!(kabar.fraud_status.as_deref(), None | Some("accept"));
    let sudah_lunas = lama == "lunas";

    match kabar.transaction_status.as_str() {
        "settlement" | "capture" if aman && kabar.status_code == "200" && !sudah_lunas && lama != "dikembalikan" => {
            Some("lunas")
        }
        "refund" | "chargeback" if lama != "dikembalikan" => Some("dikembalikan"),
        "cancel" if sudah_lunas => Some("dikembalikan"),
        "cancel" | "failure" if lama == "menunggu" => Some("gagal"),
        "expire" if lama == "menunggu" => Some("kedaluwarsa"),
        _ => None,
    }
}

/// Apply a trusted Midtrans status to its order, at most once per change, and publish a paid draft.
pub async fn terapkan_status(kabar: &StatusTransaksi) -> Result<(), OrderError> {
    let kode = &kabar.order_id;
    let is_production = laravel::config().section::<Midtrans>().is_production;
    let now = laravel::now();

    let hasil = db::transaction(async |tx| {
        let Some(row) = db::query!(
            tx,
            "SELECT id, organization_id, event_id, created_by_user_id, paket, jumlah, status FROM orders WHERE kode = {kode} AND is_production = {is_production} FOR UPDATE"
        )
        .select_one()
        .await?
        else {
            return Ok(Err(OrderError::NotFound));
        };
        let id: i64 = row.try_get("id")?;
        let org_id: i64 = row.try_get("organization_id")?;
        let event_id: Option<i64> = row.try_get("event_id")?;
        let pembeli: Option<i64> = row.try_get("created_by_user_id")?;
        let paket: String = row.try_get("paket")?;
        let jumlah: i32 = row.try_get("jumlah")?;
        let lama: String = row.try_get("status")?;

        if !kabar.jumlah_sama(jumlah) {
            return Ok(Err(OrderError::JumlahBeda));
        }
        let Some(baru) = status_baru(&lama, kabar) else {
            return Ok(Ok(None));
        };

        let lunas = baru == "lunas";
        let dibayar: Option<Timestamp> = lunas.then(|| now.timestamp());
        let berlaku: Option<Timestamp> = (lunas && paket == Paket::Tahunan.as_str())
            .then(|| (now.clone() + 365.days()).timestamp());
        let transaksi = &kabar.transaction_id;
        let metode = &kabar.payment_type;
        db::query!(
            tx,
            "UPDATE orders SET status = {baru}, midtrans_transaction_id = COALESCE({transaksi}, midtrans_transaction_id), metode_bayar = COALESCE({metode}, metode_bayar), dibayar_pada = COALESCE({dibayar}, dibayar_pada), berlaku_sampai = COALESCE({berlaku}, berlaku_sampai), updated_at = {now} WHERE id = {id}"
        )
        .update()
        .await?;
        if lunas {
            db::query!(
                tx,
                "UPDATE events SET paket = {paket}, updated_at = {now} WHERE id = {event_id} AND status = 'terbit' AND paket = 'gratis'"
            )
            .update()
            .await?;
        }
        record_activity_tx(
            tx,
            Some(org_id as u64),
            None,
            &format!("order.{baru}"),
            "order",
            Some(id as u64),
            &format!("Pembayaran paket {kode} berstatus {baru}"),
            json!({ "sebelumnya": lama, "metode": metode }),
        )
        .await?;

        Ok::<_, laravel::Error>(Ok(event_id
            .zip(pembeli)
            .filter(|_| lunas)
            .map(|(event_id, pembeli)| (org_id as u64, event_id as u64, pembeli as u64))))
    })
    .await?;

    if let Some((org_id, event_id, pembeli)) = hasil? {
        let draf = Event::find(event_id).await?.is_some_and(|event| event.status == "draf");
        // An incomplete draft stays a draft; its paid package is used when the organizer publishes...
        if draf && let Err(err) = publish_event(org_id, event_id, pembeli, true).await {
            tracing::info!(event_id, ?err, "Paid event was not published automatically");
        }
    }
    Ok(())
}

/// Pull the latest status of one order from Midtrans, in case its notification never arrived.
pub async fn sinkronkan(order: &Order) -> Result<(), OrderError> {
    let config = laravel::config().section::<Midtrans>().clone();
    let server_key = config.server_key().ok_or(OrderError::BelumAktif)?;
    if order.is_production != config.is_production {
        return Err(OrderError::NotFound);
    }

    let id = order.id as i64;
    let now = laravel::now();
    match midtrans::ambil_status(&config, server_key, &order.kode)
        .await
        .map_err(|err| OrderError::Gateway(err.to_string()))?
    {
        Some(kabar) if kabar.order_id == order.kode => terapkan_status(&kabar).await?,
        Some(_) => return Err(OrderError::Gateway("order_id tidak cocok".to_owned())),
        None => {
            db::query!("UPDATE orders SET status = 'kedaluwarsa', updated_at = {now} WHERE id = {id} AND status = 'menunggu' AND kedaluwarsa_pada <= {now}")
                .update()
                .await?;
        }
    }
    Ok(())
}

/// Check the pending orders that have waited longest since their last check.
pub async fn sinkronkan_tertunda() -> laravel::Result<()> {
    let config = laravel::config().section::<Midtrans>().clone();
    if config.server_key().is_none() {
        return Ok(());
    }
    let now = laravel::now();
    let batas = (now.clone() - 10.minutes()).timestamp();
    let orders = Order::query()
        .filter(
            Order::status.eq("menunggu") & Order::is_production.eq(config.is_production) & Order::updated_at.lt(batas),
        )
        .order_by(Order::updated_at.asc())
        .limit(50)
        .get()
        .await?;

    for order in orders {
        let id = order.id as i64;
        db::query!("UPDATE orders SET updated_at = {now} WHERE id = {id}")
            .update()
            .await?;
        if let Err(err) = sinkronkan(&order).await {
            tracing::warn!(kode = order.kode, ?err, "Could not reconcile Midtrans order");
        }
    }
    Ok(())
}
