use laravel::prelude::*;

use crate::http::handlers::{portal, welcome};

pub fn routes(route: &mut Router, portal_base_domain: &str) {
    let portal_pattern = format!("{{subdomain}}.{portal_base_domain}");

    route.domain(&portal_pattern).group(|route| {
        route.get("/", portal::home::show);
    });

    route.get("/", welcome::show);

    route.fallback(async || laravel::abort(404));
}
