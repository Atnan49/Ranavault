use laravel::auth::{Authenticate, EmailVerification};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice() -> laravel::Result<Response> {
    Ok(Response::new("Silakan verifikasi email Anda."))
}

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    verification.verify().await?;
    Ok(Redirect::to("/dashboard").with("status", "Email berhasil diverifikasi."))
}

pub fn register_routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/verifikasi-email", notice);
        route
            .get("/verifikasi-email/{id}/{hash}", verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });
}
