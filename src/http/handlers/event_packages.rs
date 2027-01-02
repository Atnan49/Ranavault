use laravel::auth::Authenticated;
use laravel::http::{HeaderMap, Json, Response, StatusCode};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::actions::events::load_org_event;
use crate::actions::orders::{OrderError, alasan_berbayar, beli_paket, isi_kategori, paket_aktif, sinkronkan};
use crate::config::{Domains, Midtrans};
use crate::http::handlers::events::{is_inertia_req, serialize_event};
use crate::http::handlers::portal::portal_scheme;
use crate::http::middleware::current_active_org;
use crate::models::{Event, Order, Paket, User};

#[laravel::query]
pub struct PackagePageQuery {
    pub order_id: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BuyPackageForm {
    #[validate(required)]
    pub paket: String,
}

async fn org_event(event_id: u64) -> laravel::Result<Event> {
    load_org_event(current_active_org()?.id, event_id)
        .await
        .map_err(|_| laravel::abort(404))
}

async fn event_orders(event: &Event) -> laravel::Result<Vec<Order>> {
    Order::query()
        .filter(
            Order::organization_id.eq(event.organization_id)
                & Order::is_production.eq(laravel::config().section::<Midtrans>().is_production)
                & (Order::event_id.eq(event.id) | Order::paket.eq(Paket::Tahunan.as_str())),
        )
        .order_by(Order::id.desc())
        .limit(20)
        .get()
        .await
}

pub async fn show(Params(event_id): Params<u64>, Query(query): Query<PackagePageQuery>) -> laravel::Result<Page> {
    let mut event = org_event(event_id).await?;
    let mut orders = event_orders(&event).await?;

    let kembali = query.order_id.and_then(|kode| {
        orders
            .iter()
            .find(|order| order.kode == kode && order.status == "menunggu")
    });
    if let Some(order) = kembali {
        if let Err(err) = sinkronkan(order).await {
            tracing::warn!(kode = order.kode, ?err, "Could not check Midtrans order");
        }
        event = org_event(event_id).await?;
        orders = event_orders(&event).await?;
    }

    let org_id = event.organization_id as i64;
    let eid = event.id as i64;
    let (isi, aktif) = laravel::db::transaction(async |tx| {
        Ok::<_, laravel::Error>((isi_kategori(tx, eid, None).await?, paket_aktif(tx, org_id, eid).await?))
    })
    .await?;
    let config = laravel::config().section::<Midtrans>().clone();
    let pesanan: Vec<Value> = orders
        .iter()
        .map(|order| {
            json!({
                "kode": order.kode,
                "paket": Paket::parse(&order.paket).map(Paket::label),
                "jumlah": order.jumlah,
                "status": order.status,
                "bayar_url": (order.status == "menunggu").then_some(&order.bayar_url),
                "metode_bayar": order.metode_bayar,
                "dibuat_pada": order.created_at.to_string(),
                "berlaku_sampai": order.berlaku_sampai.map(|t| t.to_string()),
            })
        })
        .collect();

    Ok(inertia::render(
        "Dashboard/Event/Paket",
        props! {
            "event" => serialize_event(&event),
            "portalBase" => laravel::config().section::<Domains>().portal_base_domain(),
            "portalScheme" => portal_scheme(),
            "pilihan" => Paket::ALL.map(|paket| json!({
                "slug": paket.as_str(),
                "label": paket.label(),
                "harga": paket.harga(),
            })),
            "paketEvent" => event.paket,
            "paketAktif" => aktif.map(Paket::label),
            "perluBayar" => alasan_berbayar(isi.0, isi.1).is_some(),
            "pembayaranAktif" => config.server_key().is_some(),
            "modeUji" => !config.is_production,
            "pesanan" => pesanan,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(event_id): Params<u64>,
    headers: HeaderMap,
    Valid(input): Valid<BuyPackageForm>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let paket = Paket::parse(&input.paket).ok_or_else(|| InvalidInput::new().with("paket", "Paket tidak dikenal."))?;

    let (status, pesan) = match beli_paket(active.id, event_id, &user, paket).await {
        Ok(url) => {
            return if is_inertia_req(&headers) {
                Ok(inertia::location(&url)?.into_response())
            } else {
                Ok(Response::new(Json(json!({ "bayar_url": url }))))
            };
        }
        Err(OrderError::NotFound) => return Err(laravel::abort(404)),
        Err(OrderError::Internal(err)) => return Err(err),
        Err(OrderError::Conflict(pesan)) => (StatusCode::CONFLICT, pesan),
        Err(OrderError::BelumAktif) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Pembayaran online belum aktif.".to_owned(),
        ),
        Err(err) => {
            tracing::error!(?err, "Could not open Midtrans payment page");
            (
                StatusCode::BAD_GATEWAY,
                "Halaman pembayaran belum dapat dibuka. Coba lagi beberapa saat lagi.".to_owned(),
            )
        }
    };
    if is_inertia_req(&headers) {
        Ok(Redirect::back().with("error", pesan).into_response())
    } else {
        Ok(Response::new(Json(json!({ "message": pesan }))).with_status(status))
    }
}
