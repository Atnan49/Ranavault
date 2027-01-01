pub mod home;
pub mod proofs;
pub mod registrations;

use laravel::prelude::*;

use crate::config::Domains;
use crate::models::Event;

pub async fn resolve_event(request: &Request) -> laravel::Result<Event> {
    let config = laravel::config();
    let domains = config.section::<Domains>();
    let host = request
        .header("host")
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    let suffix = format!(".{}", domains.portal_base_domain());
    let subdomain = host
        .strip_suffix(&suffix)
        .filter(|value| !value.is_empty() && !value.contains('.'))
        .or_abort(404)?;

    Event::find_published_by_subdomain(subdomain)
        .await?
        .or_abort(404)
}

pub fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
