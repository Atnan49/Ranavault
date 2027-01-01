use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::activity::record_activity;
use crate::http::handlers::auth;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPasswordInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
}

#[laravel::query]
pub struct ResetLinkQuery {
    #[default]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPasswordInput {
    #[validate(required)]
    pub token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required, min_length(8), confirmed)]
    pub password: Password,
}

pub async fn show_forgot() -> Page {
    inertia::render("Auth/LupaSandi", props! {})
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(input): Valid<ForgotPasswordInput>,
) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&input.email).await?;

    Ok(Redirect::back().with(
        "status",
        "Jika email tersebut terdaftar, kami sudah mengirim tautan atur ulang kata sandi.",
    ))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset(
    Params(token): Params<String>,
    Query(ResetLinkQuery { email }): Query<ResetLinkQuery>,
) -> Page {
    inertia::render(
        "Auth/ResetSandi",
        props! { "token" => token, "email" => email },
    )
}

pub async fn reset_password(
    passwords: Passwords<User>,
    Valid(input): Valid<ResetPasswordInput>,
) -> laravel::Result<Redirect> {
    let user = match passwords
        .reset(&input.email, &input.token, &input.password)
        .await
    {
        Ok(user) => user,
        Err(err) if err.to_string().contains("password reset token is invalid") => {
            invalid!(email => "Tautan atur ulang kata sandi tidak valid atau sudah kedaluwarsa.");
        }
        Err(err) => return Err(err),
    };

    record_activity(
        None,
        Some(user.id),
        "account.password_changed",
        "user",
        Some(user.id),
        "Kata sandi diatur ulang melalui email",
        json!({}),
    )
    .await?;

    Ok(redirect!(auth::show).with("status", "Kata sandi berhasil diperbarui. Silakan masuk."))
}
