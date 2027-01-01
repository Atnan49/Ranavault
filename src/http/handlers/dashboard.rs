use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::middleware::{ACTIVE_ORG_SESSION_KEY, current_active_org};
use crate::models::{Event, OrgRole, OrganizationMember, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SwitchOrgInput {
    #[validate(required)]
    pub organization_id: u64,
}

#[laravel::auth::page(home)]
pub async fn index() -> laravel::Result<Page> {
    let active = current_active_org()?;

    let events = Event::query()
        .filter(Event::organization_id.eq(active.id))
        .order_by(Event::id.desc())
        .get()
        .await?;

    let event_items: Vec<_> = events
        .into_iter()
        .map(|event| {
            json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "status": event.status,
            })
        })
        .collect();

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();

    Ok(inertia::render(
        "Dashboard/Index",
        props! {
            "events" => event_items,
            "portalBase" => portal_base,
        },
    ))
}

pub async fn switch_org(
    Authenticated(user): Authenticated<User>,
    session: Session,
    headers: laravel::http::HeaderMap,
    Valid(input): Valid<SwitchOrgInput>,
) -> laravel::Result<Redirect> {
    let member = OrganizationMember::first_where(
        OrganizationMember::user_id.eq(user.id)
            & OrganizationMember::organization_id.eq(input.organization_id),
    )
    .await?;

    let Some(member) = member else {
        return Err(laravel::abort(403));
    };

    session.put(ACTIVE_ORG_SESSION_KEY, input.organization_id);

    let is_owner = member.peran == OrgRole::Pemilik.as_str();
    let from_org_page = headers
        .get("referer")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|r| r.contains("/dashboard/organisasi"));

    if !is_owner && from_org_page {
        Ok(redirect!(index).with("status", "Organisasi aktif berhasil diganti."))
    } else {
        Ok(Redirect::back().with("status", "Organisasi aktif berhasil diganti."))
    }
}
