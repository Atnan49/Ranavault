use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db;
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
    let org_id_i64 = active.id as i64;

    let events = Event::query()
        .filter(Event::organization_id.eq(active.id))
        .order_by(Event::id.desc())
        .get()
        .await?;

    let pending_rows = db::query!(
        "SELECT r.event_id, COUNT(*) AS cnt
         FROM registrations r
         JOIN events e ON e.id = r.event_id
         WHERE e.organization_id = {org_id_i64} AND r.status = 'menunggu_verifikasi'
         GROUP BY r.event_id"
    )
    .select()
    .await?;
    let mut pending_by_event: HashMap<u64, i64> = HashMap::new();
    for row in pending_rows {
        let eid: i64 = row.try_get("event_id")?;
        let cnt: i64 = row.try_get("cnt")?;
        pending_by_event.insert(eid as u64, cnt);
    }

    let quota_rows = db::query!(
        "SELECT c.event_id, COALESCE(SUM(c.terisi), 0)::BIGINT AS used, COALESCE(SUM(c.kuota), 0)::BIGINT AS cap
         FROM categories c
         JOIN events e ON e.id = c.event_id
         WHERE e.organization_id = {org_id_i64} AND c.diarsipkan_pada IS NULL
         GROUP BY c.event_id"
    )
    .select()
    .await?;
    let mut quota_by_event: HashMap<u64, (i64, i64)> = HashMap::new();
    for row in quota_rows {
        let eid: i64 = row.try_get("event_id")?;
        let used: i64 = row.try_get("used")?;
        let cap: i64 = row.try_get("cap")?;
        quota_by_event.insert(eid as u64, (used, cap));
    }

    let member_rows = db::query!(
        "SELECT peran, COUNT(*) AS cnt
         FROM organization_members
         WHERE organization_id = {org_id_i64}
         GROUP BY peran"
    )
    .select()
    .await?;
    let mut pemilik = 0i64;
    let mut admin_event = 0i64;
    let mut verifikator = 0i64;
    let mut petugas_check_in = 0i64;
    for row in member_rows {
        let peran: String = row.try_get("peran")?;
        let cnt: i64 = row.try_get("cnt")?;
        match peran.as_str() {
            "pemilik" => pemilik = cnt,
            "admin_event" => admin_event = cnt,
            "verifikator" => verifikator = cnt,
            "petugas_check_in" => petugas_check_in = cnt,
            _ => {}
        }
    }
    let member_summary = json!({
        "total": pemilik + admin_event + verifikator + petugas_check_in,
        "pemilik": pemilik,
        "admin_event": admin_event,
        "verifikator": verifikator,
        "petugas_check_in": petugas_check_in,
    });

    let now_ts = laravel::now().timestamp();
    let event_items: Vec<_> = events
        .into_iter()
        .map(|event| {
            let phase = crate::actions::events::compute_event_phase(&event, now_ts);
            let pending_payment_count = pending_by_event.get(&event.id).copied().unwrap_or(0);
            let (registered_count, total_quota) =
                quota_by_event.get(&event.id).copied().unwrap_or((0, 0));
            json!({
                "id": event.id,
                "judul": event.judul,
                "subdomain": event.subdomain,
                "status": event.status,
                "phase": phase.as_str(),
                "jenis": event.jenis,
                "tanggal_mulai": event.tanggal_mulai.map(|d| d.to_string()),
                "tanggal_selesai": event.tanggal_selesai.map(|d| d.to_string()),
                "pending_payment_count": pending_payment_count,
                "registered_count": registered_count,
                "total_quota": total_quota,
            })
        })
        .collect();

    let portal_base = laravel::config()
        .section::<crate::config::Domains>()
        .portal_base_domain();
    let can_manage_events = matches!(active.role, OrgRole::Pemilik | OrgRole::AdminEvent);

    Ok(inertia::render(
        "Dashboard/Index",
        props! {
            "events" => event_items,
            "portalBase" => portal_base,
            "canManageEvents" => can_manage_events,
            "memberSummary" => member_summary,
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
