pub mod home;
pub mod proofs;
pub mod registrations;

use laravel::prelude::*;

use crate::models::Event;

pub async fn resolve_event(subdomain: &str) -> laravel::Result<Event> {
    let normalized = subdomain.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.contains('.') {
        return Err(laravel::abort(404));
    }

    Event::find_published_by_subdomain(&normalized)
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
