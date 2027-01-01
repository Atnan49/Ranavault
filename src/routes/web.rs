use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitBody, Throttle, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{account, auth, dashboard, passwords, portal, verification, welcome};

pub fn routes(route: &mut Router, app_domain: &str, portal_base_domain: &str) {
    let portal_pattern = format!("{{subdomain}}.{portal_base_domain}");

    route.domain(app_domain).group(|route| {
        route.get("/", welcome::show);

        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/masuk", auth::show);
            route.post("/daftar", auth::signup);
            route.post("/masuk", auth::login);
            route.get("/auth/google/redirect", auth::google_redirect);
            route.get("/auth/google/callback", auth::google_callback);
            route.get("/lupa-sandi", passwords::show_forgot);
            route.post("/lupa-sandi", passwords::send_reset_link);
            route.get("/reset-sandi/{token}", passwords::show_reset);
            route.post("/reset-sandi", passwords::reset_password);
        });

        route.middleware(Authenticate).group(|route| {
            route.post("/keluar", auth::logout);

            route.get("/verifikasi-email", verification::notice);
            route
                .post("/verifikasi-email", verification::resend)
                .middleware(Throttle::per_minute(6).bucket("verification-resend"));
            route
                .get("/verifikasi-email/{id}/{hash}", verification::verify)
                .middleware(Throttle::per_minute(6).bucket("verification-verify"));

            route.get("/dashboard", dashboard::index);
            route.get("/dashboard/akun", account::show);
            route.put("/dashboard/akun/profil", account::update_profile);
            route.put("/dashboard/akun/sandi", account::update_password);
            route.post(
                "/dashboard/akun/keluar-perangkat-lain",
                account::revoke_other_sessions,
            );
        });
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
