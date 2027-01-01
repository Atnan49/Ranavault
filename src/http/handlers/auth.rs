use laravel::auth::{Auth, EmailVerification};
use laravel::auth::social::{self, Provider};
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::auth::{AuthError, link_or_create_google_user};
use crate::actions::organizations::create_personal_organization_tx;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::query]
pub struct AuthPageQuery {
    #[default]
    pub tab: String,
    #[default]
    pub intended: String,
}

fn is_safe_intended_path(value: &str) -> bool {
    value.starts_with('/')
        && !value.starts_with("//")
        && !value.contains('\\')
        && value
            .bytes()
            .all(|b| b >= 0x20 && b != 0x7f && !b.is_ascii_whitespace())
}

#[laravel::auth::page(login)]
pub async fn show(Query(query): Query<AuthPageQuery>, request: Request) -> Page {
    if !query.intended.is_empty() && is_safe_intended_path(&query.intended) {
        if let Ok(session) = request.session() {
            session.put("url.intended", &query.intended);
        }
    }

    let tab = if query.tab == "daftar" {
        "daftar"
    } else {
        "masuk"
    };

    inertia::render("Auth/Masuk", props! { "tab" => tab })
}

#[laravel::input]
#[validate(anyone)]
pub struct SignupInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, min_length(8), confirmed)]
    pub password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

pub async fn signup(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(input): Valid<SignupInput>,
) -> laravel::Result<Redirect> {
    let email = input.email.trim().to_ascii_lowercase();
    let name = input.name.trim().to_owned();

    if User::first_where(User::email.eq(&email)).await?.is_some() {
        invalid!(email => "Email sudah terdaftar.");
    }

    let created = db::transaction(async |tx| {
        let user = create!(User {
            name: &name,
            email: &email,
            email_verified_at: None::<laravel::time::Timestamp>,
            password: input.password,
        })
        .await?;

        let org_id = create_personal_organization_tx(tx, user.id, &name).await?;
        Ok::<(User, u64), laravel::Error>((user, org_id))
    })
    .await;

    let (user, _org_id) = match created {
        Ok(pair) => pair,
        Err(err) if db::is_unique_violation(&err) && err.to_string().contains("users_email") => {
            invalid!(email => "Email sudah terdaftar.");
        }
        Err(err) => return Err(err),
    };

    auth.login(&user).await?;
    verification.send_link(&user).await?;

    Ok(Redirect::intended(dashboard::index, ()))
}

pub async fn login(
    auth: Auth<User>,
    Valid(input): Valid<LoginInput>,
) -> laravel::Result<Redirect> {
    let email = input.email.trim().to_ascii_lowercase();

    if let Err(err) = auth
        .attempt(&email, &input.password)
        .remember(input.remember)
        .await
    {
        if err.to_string().contains("credentials do not match") {
            invalid!(email => "Email atau kata sandi tidak cocok.");
        }
        return Err(err);
    }

    Ok(Redirect::intended(dashboard::index, ()))
}

pub async fn logout(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    auth.logout().await?;
    if let Ok(session) = request.session() {
        session.invalidate()?;
    }
    Ok(redirect!(show))
}

pub async fn google_redirect() -> laravel::Result<Redirect> {
    social::redirect(Provider::new("google"))
}

pub async fn google_callback(auth: Auth<User>) -> laravel::Result<Redirect> {
    let profile = match social::user(Provider::new("google")).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => {
            return Ok(redirect!(show).with("error", "Masuk dengan Google dibatalkan."));
        }
        Err(social::Error::InvalidState) => {
            return Ok(redirect!(show).with(
                "error",
                "Sesi login Google sudah kedaluwarsa. Silakan coba lagi.",
            ));
        }
        Err(err) => return Err(err.into()),
    };
    let Some(email) = profile.verified_email() else {
        return Ok(redirect!(show).with("error", "Email Google belum terverifikasi."));
    };

    let name = profile.name.as_deref().unwrap_or(email);
    match link_or_create_google_user(email, name, &profile.id).await {
        Ok(user) => {
            auth.login(&user).remember(true).await?;
            Ok(Redirect::intended(dashboard::index, ()))
        }
        Err(AuthError::UnverifiedEmailConflict) => Ok(redirect!(show).with(
            "error",
            "Email sudah terdaftar tetapi belum terverifikasi. Masuk dengan email dan kata sandi terlebih dahulu.",
        )),
        Err(AuthError::Database(message)) => Err(laravel::Error::msg(message)),
    }
}
