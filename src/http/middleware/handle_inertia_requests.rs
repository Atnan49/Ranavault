use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::middleware::ActiveOrganization;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let auth_user = request.user::<User>().await?.map(|user| {
            json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "verified": user.email_verified_at.is_some(),
                "has_password": user.password.is_some(),
            })
        });

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            error => request.session().ok().and_then(|session| session.get::<String>("error")),
            auth => json!({ "user": auth_user }),
            org => inertia::lazy(async || {
                Ok::<_, laravel::Error>(
                    laravel::context::get_hidden::<ActiveOrganization>("active_org").map(|org| {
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
                    }),
                )
            }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
