use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::middleware::{ACTIVE_ORG_SESSION_KEY, current_active_org};
use crate::models::{Event, OrganizationMember, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SwitchOrgInput {
    #[validate(required)]
    pub organization_id: u64,
}

pub async fn index() -> laravel::Result<Page> {
    let active = current_active_org()?;

    let events = Event::query()
        .filter(Event::organization_id.eq(active.id))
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
    Valid(input): Valid<SwitchOrgInput>,
) -> laravel::Result<Redirect> {
    let is_member = OrganizationMember::first_where(
        OrganizationMember::user_id.eq(user.id)
            & OrganizationMember::organization_id.eq(input.organization_id),
    )
    .await?
    .is_some();

    laravel::abort_unless(is_member, 403)?;

    session.put(ACTIVE_ORG_SESSION_KEY, input.organization_id);

    Ok(Redirect::back().with("status", "Organisasi aktif berhasil diganti."))
}
