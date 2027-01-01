use laravel::http::middleware::{LimitBody, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{auth, portal, welcome};

pub fn routes(route: &mut Router, app_domain: &str, portal_base_domain: &str) {
    let portal_pattern = format!("{{subdomain}}.{portal_base_domain}");

    route.domain(app_domain).group(|route| {
        route.get("/", welcome::show);
        route.post("/daftar", auth::signup);
        route.post("/masuk", auth::login);
        route.get("/auth/google/redirect", auth::google_redirect);
        route.get("/auth/google/callback", auth::google_callback);
        crate::http::handlers::verification::register_routes(route);
    });

    route.domain(&portal_pattern).group(|route| {
        route.get("/", portal::home::show);
        route.post("/daftar/{category_id}", portal::registrations::store);
        route
            .post("/status/{registration_id}/bukti", portal::proofs::store)
            .middleware((ValidateSignature, LimitBody::megabytes(6)));
        route
            .get("/berkas-privat/{payment_id}", portal::proofs::show)
            .middleware(ValidateSignature);
    });

    route.fallback(async || laravel::abort(404));
}
