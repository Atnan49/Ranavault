use laravel::auth::{Auth, Authenticated, EmailVerification};
use laravel::db;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::activity::record_activity;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfileInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    pub current_password: Option<Password>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePasswordInput {
    pub current_password: Option<Password>,
    #[validate(required, min_length(8), confirmed)]
    pub password: Password,
}

pub async fn show(user: Authenticated<User>) -> Page {
    inertia::render(
        "Dashboard/Akun",
        props! {
            "profile" => json!({
                "name": user.name,
                "email": user.email,
                "email_verified": user.email_verified_at.is_some(),
                "has_password": user.password.is_some(),
            })
        },
    )
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    verification: EmailVerification<User>,
    Valid(input): Valid<UpdateProfileInput>,
) -> laravel::Result<Redirect> {
    let new_email = input.email.trim().to_ascii_lowercase();
    let email_changed = new_email != user.email.to_ascii_lowercase();

    if email_changed {
        if let Some(existing_hash) = user.password.as_ref() {
            let valid = match input.current_password.as_ref() {
                Some(pw) => hash::check(pw, existing_hash).await,
                None => false,
            };
            if !valid {
                invalid!(current_password => "Masukkan kata sandi saat ini yang benar untuk mengganti email.");
            }
        }

        let taken = User::first_where(User::email.eq(&new_email) & User::id.ne(user.id))
            .await?
            .is_some();
        if taken {
            invalid!(email => "Email sudah dipakai akun lain.");
        }
    }

    let name = input.name.trim().to_owned();
    if email_changed {
        let updated = update!(user {
            name: &name,
            email: &new_email,
            email_verified_at: None::<laravel::time::Timestamp>,
        })
        .await;
        if let Err(err) = updated {
            if db::is_unique_violation(&err) && err.to_string().contains("users_email") {
                invalid!(email => "Email sudah dipakai akun lain.");
            }
            return Err(err);
        }
        verification.send_link(&user).await?;
    } else {
        update!(user { name: &name }).await?;
    }

    let message = if email_changed {
        "Profil diperbarui. Tautan verifikasi dikirim ke email baru Anda."
    } else {
        "Profil diperbarui."
    };

    Ok(Redirect::back().with("status", message))
}

pub async fn update_password(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<UpdatePasswordInput>,
) -> laravel::Result<Redirect> {
    if let Some(existing_hash) = user.password.as_ref() {
        let valid = match input.current_password.as_ref() {
            Some(pw) => hash::check(pw, existing_hash).await,
            None => false,
        };
        if !valid {
            invalid!(current_password => "Kata sandi saat ini tidak cocok.");
        }
    }

    auth.update_password(&input.password).await?;

    record_activity(
        None,
        Some(user.id),
        "account.password_changed",
        "user",
        Some(user.id),
        "Kata sandi akun diperbarui",
        json!({}),
    )
    .await?;

    Ok(Redirect::back().with("status", "Kata sandi berhasil diperbarui."))
}

pub async fn revoke_other_sessions(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let uid = user.id as i64;
    let current_id = request.session().ok().map(|s| s.id().to_owned()).unwrap_or_default();
    let has_remember_cookie = auth.via_remember().await?
        || request
            .header("cookie")
            .is_some_and(|c| c.contains("remember_web"));

    // shortcut: targets database session table; add driver branch if moving sessions to redis
    db::query!("DELETE FROM sessions WHERE user_id = {uid} AND id <> {current_id}")
        .delete()
        .await?;

    let new_token = laravel::str::random(60);
    db::query!("UPDATE users SET remember_token = {new_token} WHERE id = {uid}")
        .update()
        .await?;

    if has_remember_cookie {
        let fresh_user = User::find_or_fail(user.id).await?;
        auth.login(&fresh_user).remember(true).await?;
    }

    record_activity(
        None,
        Some(user.id),
        "account.sessions_revoked",
        "user",
        Some(user.id),
        "Seluruh sesi perangkat lain dikeluarkan",
        json!({}),
    )
    .await?;

    Ok(Redirect::back().with("status", "Seluruh sesi di perangkat lain sudah dikeluarkan."))
}
