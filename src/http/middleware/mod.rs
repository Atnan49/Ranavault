mod handle_inertia_requests;
pub mod org_context;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use org_context::{
    ACTIVE_ORG_SESSION_KEY, ActiveOrganization, OrgSummary, current_active_org,
    require_event_manager, require_owner, require_participant_reviewer,
    resolve_active_organization, resolve_optional_active_organization,
};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
