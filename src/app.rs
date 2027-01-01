use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            let domains = config.section::<crate::config::Domains>();
            let app_domain = domains.app_domain();
            let portal_base = domains.portal_base_domain();

            routing
                .web(move |route| routes::web::routes(route, &app_domain, &portal_base))
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let domains = config.section::<crate::config::Domains>();
            let extra = domains.extra_trusted_hosts();
            if !extra.is_empty() {
                let mut hosts = vec![
                    domains.app_domain(),
                    format!("*.{}", domains.portal_base_domain()),
                ];
                hosts.extend(extra);
                middleware.trust_hosts(hosts);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
