use laravel::auth::{Auth, Authenticated};
use laravel::http::{Json, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::invitations::{
    InviteError, accept_invitation, cancel_invitation, create_invitation, load_invitation_preview,
};
use crate::http::handlers::dashboard;
use crate::http::middleware::{ACTIVE_ORG_SESSION_KEY, current_active_org};
use crate::models::{OrgRole, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateInvitationInput {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required)]
    pub peran: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<CreateInvitationInput>,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    let Some(role) = OrgRole::parse(&input.peran) else {
        invalid!(peran => "Peran tidak valid.");
    };

    match create_invitation(active.id, user.id, &input.email, role).await {
        Ok(_) => Ok(Redirect::back()
            .with("status", "Undangan panitia sudah dikirim lewat email.")
            .into_response()),
        Err(InviteError::AlreadyMember) => Ok(Response::new(Json(json!({
            "message": "Email tersebut sudah menjadi anggota organisasi ini."
        })))
        .with_status(StatusCode::UNPROCESSABLE_ENTITY)),
        Err(err) => Err(laravel::Error::msg(err.to_string())),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(invitation_id): Params<u64>,
) -> laravel::Result<Redirect> {
    let active = current_active_org()?;
    match cancel_invitation(active.id, user.id, invitation_id).await {
        Ok(()) => Ok(Redirect::back().with("status", "Undangan dibatalkan.")),
        Err(InviteError::NotFound) => Err(laravel::abort(404)),
        Err(err) => Err(laravel::Error::msg(err.to_string())),
    }
}

pub async fn show(Params(kode): Params<String>) -> laravel::Result<Response> {
    let Some(preview) = load_invitation_preview(&kode).await? else {
        return Err(laravel::abort(404));
    };

    let logged_in = if let Ok(auth) = laravel::resolve::<Auth<User>>().await {
        auth.user().await.ok().flatten().is_some()
    } else {
        false
    };

    Ok(inertia::render(
        "Undangan/Tampil",
        props! {
            "kode" => kode,
            "invitation" => json!({
                "org_name": preview.org_name,
                "role": preview.role,
                "role_label": preview.role_label,
                "status": preview.status,
            }),
            "loggedIn" => logged_in,
        },
    )
    .into_response())
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(kode): Params<String>,
) -> laravel::Result<Response> {
    match accept_invitation(&kode, user.id, &user.email).await {
        Ok(org_id) => {
            session.put(ACTIVE_ORG_SESSION_KEY, org_id);
            Ok(redirect!(dashboard::index)
                .with("status", "Anda berhasil bergabung ke organisasi.")
                .into_response())
        }
        Err(InviteError::NotFound) => Err(laravel::abort(404)),
        Err(InviteError::EmailMismatch) => Ok(Response::new(Json(json!({
            "message": "Email akun Anda tidak cocok dengan email undangan."
        })))
        .with_status(StatusCode::FORBIDDEN)),
        Err(InviteError::Unavailable) => Ok(Response::new(Json(json!({
            "message": "Undangan sudah kedaluwarsa, dibatalkan, atau sudah dipakai."
        })))
        .with_status(StatusCode::GONE)),
        Err(err) => Err(laravel::Error::msg(err.to_string())),
    }
}
