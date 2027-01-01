use laravel::auth::Auth;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::middleware::ActiveOrganization;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let auth_user = if let Ok(auth) = laravel::resolve::<Auth<User>>().await {
            auth.user().await.ok().flatten().map(|user| {
                json!({
                    "id": user.id,
                    "name": user.name,
                    "email": user.email,
                    "verified": user.email_verified_at.is_some(),
                    "has_password": user.password.is_some(),
                })
            })
        } else {
            None
        };

        let active_org = laravel::context::get_hidden::<ActiveOrganization>("active_org");
        let org_payload = active_org.map(|org| {
            json!({
                "active": {
                    "id": org.id,
                    "nama": org.nama,
                    "slug": org.slug,
                    "role": org.role.as_str(),
                    "role_label": org.role.label(),
                },
                "list": org.memberships,
            })
        });

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": auth_user }),
            org => org_payload,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
