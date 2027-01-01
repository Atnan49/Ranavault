use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::hash::Password;
use laravel::http::{Json, Response, StatusCode};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::auth::{AuthError, link_or_create_google_user};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignupInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, min_length(8))]
    pub password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
}

pub async fn signup(
    auth: Auth<User>,
    Valid(input): Valid<SignupInput>,
) -> laravel::Result<Response> {
    let email = input.email.trim().to_ascii_lowercase();

    if User::first_where(User::email.eq(&email)).await?.is_some() {
        return Ok(Response::new(Json(json!({ "message": "Email sudah terdaftar." })))
            .with_status(StatusCode::CONFLICT));
    }

    let user = match create!(User {
        name: input.name.trim(),
        email: &email,
        email_verified_at: None::<laravel::time::Timestamp>,
        password: input.password,
    })
    .await
    {
        Ok(user) => user,
        Err(err) if laravel::db::is_unique_violation(&err) => {
            return Ok(Response::new(Json(json!({ "message": "Email sudah terdaftar." })))
                .with_status(StatusCode::CONFLICT));
        }
        Err(err) => return Err(err),
    };

    auth.login(&user).await?;

    Ok(Response::new(Json(json!({ "user": { "id": user.id, "email": user.email } })))
        .with_status(StatusCode::CREATED))
}

pub async fn login(
    auth: Auth<User>,
    Valid(input): Valid<LoginInput>,
) -> laravel::Result<Response> {
    let email = input.email.trim().to_ascii_lowercase();

    let user = auth.attempt(&email, &input.password).await?;

    Ok(Response::new(Json(json!({ "user": { "id": user.id, "email": user.email } }))))
}

pub async fn google_redirect() -> laravel::Result<Redirect> {
    social::redirect(Provider::new("google"))
}

pub async fn google_callback(auth: Auth<User>) -> laravel::Result<Response> {
    let profile = social::user(Provider::new("google")).await?;
    let Some(email) = profile.verified_email() else {
        return Ok(Response::new(Json(json!({ "message": "Email Google belum terverifikasi." })))
            .with_status(StatusCode::FORBIDDEN));
    };

    let name = profile.name.as_deref().unwrap_or(email);
    match link_or_create_google_user(email, name, &profile.id).await {
        Ok(user) => {
            auth.login(&user).remember(true).await?;
            Ok(Response::new(Json(json!({ "user": { "id": user.id, "email": user.email } }))))
        }
        Err(AuthError::UnverifiedEmailConflict) => Ok(Response::new(Json(json!({
            "message": "Email sudah terdaftar tetapi belum terverifikasi. Masuk dengan email dan kata sandi terlebih dahulu."
        })))
        .with_status(StatusCode::CONFLICT)),
        Err(AuthError::Database(message)) => Err(laravel::Error::msg(message)),
    }
}
