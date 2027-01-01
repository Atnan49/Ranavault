use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{LimitBody, Throttle, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{
    account, auth, dashboard, events, invitations, media, organization, passwords, portal,
    verification, welcome,
};
use crate::http::middleware::{
    require_event_manager, require_owner, resolve_active_organization,
    resolve_optional_active_organization,
};

pub fn routes(route: &mut Router, app_domain: &str, portal_base_domain: &str) {
    let portal_pattern = format!("{{subdomain}}.{portal_base_domain}");

    route.domain(app_domain).group(|route| {
        route.get("/", welcome::show);
        route.get("/syarat", welcome::syarat);
        route.get("/privasi", welcome::privasi);
        route.get("/undangan/{kode}", invitations::show);

        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/masuk", auth::show);
            route.post("/daftar", auth::signup);
            route.post("/masuk", auth::login);
            route.get("/auth/google/redirect", auth::google_redirect);
            route.get("/auth/google/callback", auth::google_callback);
            route.get("/lupa-sandi", passwords::show_forgot);
            route
                .post("/lupa-sandi", passwords::send_reset_link)
                .middleware(Throttle::per_minute(5).bucket("password-reset"));
            route.get("/reset-sandi/{token}", passwords::show_reset);
            route.post("/reset-sandi", passwords::reset_password);
        });

        route.middleware(Authenticate).group(|route| {
            route.post("/keluar", auth::logout);
            route.post("/undangan/{kode}/terima", invitations::accept);

            route.get("/verifikasi-email", verification::notice);
            route
                .post("/verifikasi-email", verification::resend)
                .middleware(Throttle::per_minute(6).bucket("verification-resend"));
            route
                .get("/verifikasi-email/{id}/{hash}", verification::verify)
                .middleware(Throttle::per_minute(6).bucket("verification-verify"));

            route
                .middleware(resolve_optional_active_organization)
                .group(|route| {
                    route.get("/dashboard/akun", account::show);
                    route.put("/dashboard/akun/profil", account::update_profile);
                    route.put("/dashboard/akun/sandi", account::update_password);
                    route.post(
                        "/dashboard/akun/keluar-perangkat-lain",
                        account::revoke_other_sessions,
                    );
                });

            route
                .middleware(resolve_active_organization)
                .group(|route| {
                    route.get("/dashboard", dashboard::index);
                    route.post("/dashboard/organisasi-aktif", dashboard::switch_org);
                    route.get("/media/{token}", media::show_app);
                    route.get("/dashboard/event/{event_id}", events::show);

                    route.middleware(require_event_manager).group(|route| {
                        route.get("/dashboard/buat", events::create_page);
                        route.post("/dashboard/buat", events::store_draft);
                        route.get("/dashboard/cek-subdomain", events::check_subdomain);
                        route.get("/dashboard/event/{event_id}/buat/{langkah}", events::wizard_step);
                        route.put("/dashboard/event/{event_id}/buat/1", events::update_basics);
                        route.put("/dashboard/event/{event_id}/buat/2", events::update_identity);
                        route.put("/dashboard/event/{event_id}/buat/6", events::update_payment);
                        route
                            .post(
                                "/dashboard/event/{event_id}/media/{slot}",
                                events::upload_media,
                            )
                            .middleware(LimitBody::megabytes(3));
                        route.put("/dashboard/event/{event_id}/bagian", events::update_sections);
                        route.get(
                            "/dashboard/event/{event_id}/pengaturan",
                            events::settings_page,
                        );
                        route.put(
                            "/dashboard/event/{event_id}/pengaturan",
                            events::update_settings,
                        );
                        route.post("/dashboard/event/{event_id}/terbitkan", events::publish);
                        route.post("/dashboard/event/{event_id}/arsipkan", events::archive);
                    });

                    route.middleware(require_owner).group(|route| {
                        route.delete("/dashboard/event/{event_id}", events::destroy);
                        route.get("/dashboard/organisasi", organization::show);
                        route.put("/dashboard/organisasi/profil", organization::update_profile);
                        route.put(
                            "/dashboard/organisasi/identitas",
                            organization::update_brand_kit,
                        );
                        route.put(
                            "/dashboard/organisasi/anggota/{member_id}/peran",
                            organization::update_member_role,
                        );
                        route.delete(
                            "/dashboard/organisasi/anggota/{member_id}",
                            organization::remove_member,
                        );
                        route
                            .post("/dashboard/organisasi/undangan", invitations::store)
                            .middleware(RequireVerifiedEmail);
                        route.delete(
                            "/dashboard/organisasi/undangan/{invitation_id}",
                            invitations::destroy,
                        );
                    });
                });
        });
    });

    route.domain(&portal_pattern).group(|route| {
        route.get("/", portal::home::show);
        route.get("/media/{token}", media::show_portal);
        route.post("/daftar/{category_id}", portal::registrations::store);
        route
            .post("/status/{registration_id}/bukti", portal::proofs::store)
            .middleware((ValidateSignature, LimitBody::megabytes(6)));
        route
            .get("/berkas-privat/{payment_id}", portal::proofs::show)
            .middleware(ValidateSignature);
    });

    route.fallback(async || laravel::abort(404));
}
