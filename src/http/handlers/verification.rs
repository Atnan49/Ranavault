use laravel::auth::{Authenticated, EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(dashboard::index, ()).into_response();
    }

    inertia::render("Auth/VerifikasiEmail", props! { "email" => &user.email }).into_response()
}

pub async fn resend(
    user: Authenticated<User>,
    verification: EmailVerification<User>,
) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(dashboard::index, ()));
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "Tautan verifikasi baru sudah dikirim ke email Anda."))
}

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(notice).with(
                "status",
                "Tautan verifikasi sudah kedaluwarsa atau tidak valid. Silakan minta tautan baru.",
            ));
        }
        return Err(error);
    }

    Ok(Redirect::intended(dashboard::index, ()).with("status", "Email berhasil diverifikasi."))
}
