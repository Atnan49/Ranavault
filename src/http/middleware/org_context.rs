use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{OrgRole, User};

pub const ACTIVE_ORG_SESSION_KEY: &str = "active_organization_id";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgSummary {
    pub id: u64,
    pub nama: String,
    pub slug: String,
    pub role: String,
    pub role_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveOrganization {
    pub id: u64,
    pub nama: String,
    pub slug: String,
    pub info_pembayaran: Option<String>,
    pub role: OrgRole,
    pub memberships: Vec<OrgSummary>,
}

pub async fn load_user_memberships(user_id: u64) -> laravel::Result<Vec<(OrgSummary, Option<String>)>> {
    let uid = user_id as i64;
    let rows = db::query!(
        "SELECT o.id, o.nama, o.slug, o.info_pembayaran, m.peran FROM organization_members m INNER JOIN organizations o ON o.id = m.organization_id WHERE m.user_id = {uid} ORDER BY o.id ASC"
    )
    .select()
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let nama: String = row.try_get("nama")?;
        let slug: String = row.try_get("slug")?;
        let info_pembayaran: Option<String> = row.try_get("info_pembayaran")?;
        let peran: String = row.try_get("peran")?;
        let role = OrgRole::parse(&peran).ok_or_else(|| laravel::Error::msg("invalid role in DB"))?;
        out.push((
            OrgSummary {
                id: id as u64,
                nama,
                slug,
                role: role.as_str().to_owned(),
                role_label: role.label().to_owned(),
            },
            info_pembayaran,
        ));
    }
    Ok(out)
}

pub async fn resolve_active_org_for_request(
    user_id: u64,
    request: &Request,
) -> laravel::Result<Option<ActiveOrganization>> {
    let items = load_user_memberships(user_id).await?;
    if items.is_empty() {
        return Ok(None);
    }

    let requested_id = request
        .session()
        .ok()
        .and_then(|s| s.get::<u64>(ACTIVE_ORG_SESSION_KEY));

    let chosen_idx = requested_id
        .and_then(|req_id| items.iter().position(|(summary, _)| summary.id == req_id))
        .unwrap_or(0);

    let (chosen, info_pembayaran) = items[chosen_idx].clone();
    if let Ok(session) = request.session() {
        if requested_id != Some(chosen.id) {
            session.put(ACTIVE_ORG_SESSION_KEY, chosen.id);
        }
    }

    let role = OrgRole::parse(&chosen.role).ok_or_else(|| laravel::Error::msg("invalid role"))?;
    let memberships = items.into_iter().map(|(summary, _)| summary).collect();

    Ok(Some(ActiveOrganization {
        id: chosen.id,
        nama: chosen.nama,
        slug: chosen.slug,
        info_pembayaran,
        role,
        memberships,
    }))
}

#[middleware]
pub async fn resolve_active_organization(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(active) = resolve_active_org_for_request(user.id, &request).await? else {
        laravel::abort!(403);
    };

    laravel::context::add_hidden("active_org", active);
    Ok(next.run(request).await)
}

#[middleware]
pub async fn resolve_optional_active_organization(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(active) = resolve_active_org_for_request(user.id, &request).await? {
        laravel::context::add_hidden("active_org", active);
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_owner(request: Request, next: Next) -> laravel::Result<Response> {
    let active = current_active_org()?;
    laravel::abort_unless(active.role == OrgRole::Pemilik, 403)?;
    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_event_manager(request: Request, next: Next) -> laravel::Result<Response> {
    let active = current_active_org()?;
    laravel::abort_unless(
        matches!(active.role, OrgRole::Pemilik | OrgRole::AdminEvent),
        403,
    )?;
    Ok(next.run(request).await)
}

#[middleware]
pub async fn require_participant_reviewer(
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let active = current_active_org()?;
    laravel::abort_unless(
        matches!(
            active.role,
            OrgRole::Pemilik | OrgRole::AdminEvent | OrgRole::Verifikator
        ),
        403,
    )?;
    Ok(next.run(request).await)
}

pub fn current_active_org() -> laravel::Result<ActiveOrganization> {
    laravel::context::get_hidden::<ActiveOrganization>("active_org")
        .ok_or_else(|| laravel::abort(403))
}
