use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::midtrans_notifications;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.post("/midtrans/notifikasi", midtrans_notifications::store);
}
