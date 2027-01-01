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
) -> laravel::Result<Redirect> {
    let active = current_active_org()?;
    let Some(role) = OrgRole::parse(&input.peran) else {
        invalid!(peran => "Peran tidak valid.");
    };

    match create_invitation(active.id, user.id, &input.email, role).await {
        Ok(_) => Ok(Redirect::back().with("status", "Undangan panitia sudah dikirim lewat email.")),
        Err(InviteError::AlreadyMember) => {
            invalid!(email => "Email tersebut sudah menjadi anggota organisasi ini.");
        }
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
    request: Request,
) -> laravel::Result<Response> {
    let is_inertia = request.header("x-inertia").is_some();

    match accept_invitation(&kode, user.id, &user.email).await {
        Ok(org_id) => {
            session.put(ACTIVE_ORG_SESSION_KEY, org_id);
            Ok(redirect!(dashboard::index)
                .with("status", "Anda berhasil bergabung ke organisasi.")
                .into_response())
        }
        Err(InviteError::NotFound) => Err(laravel::abort(404)),
        Err(InviteError::EmailMismatch) => {
            let msg = "Email akun Anda tidak cocok dengan email undangan.";
            if is_inertia {
                Ok(Redirect::back().with("status", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::FORBIDDEN))
            }
        }
        Err(InviteError::AlreadyMember) => {
            let msg = "Anda sudah menjadi anggota organisasi ini.";
            if is_inertia {
                Ok(Redirect::back().with("status", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        Err(InviteError::Unavailable) => {
            let msg = "Undangan sudah kedaluwarsa, dibatalkan, atau sudah dipakai.";
            if is_inertia {
                Ok(Redirect::back().with("status", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg }))).with_status(StatusCode::GONE))
            }
        }
        Err(err) => Err(laravel::Error::msg(err.to_string())),
    }
}
