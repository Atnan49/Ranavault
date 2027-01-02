use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::model::create;

use crate::models::{Event, Organization};

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub async fn create_test_event(subdomain: &str, judul: &str, status: &str) -> laravel::Result<Event> {
    let org_slug = format!("org-{subdomain}");
    let org = match Organization::first_where(Organization::slug.eq(&org_slug)).await? {
        Some(existing) => existing,
        None => {
            create!(Organization {
                nama: format!("Org {judul}"),
                slug: &org_slug,
            })
            .await?
        }
    };

    create!(Event {
        organization_id: org.id,
        subdomain,
        judul,
        status,
    })
    .await
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("MIDTRANS_IS_PRODUCTION", "false"),
            ("MIDTRANS_SERVER_KEY", "server-key-uji"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
