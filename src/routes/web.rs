use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{LimitBody, Throttle, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{
    account, auth, dashboard, event_announcements, event_branding, event_categories,
    event_documents, event_forms, event_participants, events, invitations, media, organization,
    passwords, portal, verification, welcome,
};
use crate::http::middleware::{
    require_event_manager, require_owner, require_participant_reviewer,
    resolve_active_organization, resolve_optional_active_organization,
};

pub fn routes(route: &mut Router, app_domain: &str, portal_base_domain: &str) {
    let portal_pattern = format!("{{subdomain}}.{portal_base_domain}");

    route.domain(app_domain).group(|route| {
        route.get("/", welcome::show);
        route.get("/syarat", welcome::syarat);
        route.get("/privasi", welcome::privasi);
        route.get("/pengembalian", welcome::pengembalian);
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

                    route.middleware(require_participant_reviewer).group(|route| {
                        route.get(
                            "/dashboard/event/{event_id}/peserta",
                            event_participants::index,
                        );
                        route.get(
                            "/dashboard/event/{event_id}/peserta/{reg_id}",
                            event_participants::show,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/peserta/{reg_id}/setujui",
                            event_participants::approve,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/peserta/{reg_id}/tolak",
                            event_participants::reject,
                        );
                        route.get(
                            "/dashboard/event/{event_id}/peserta/{reg_id}/berkas/{answer_id}",
                            event_participants::download_answer_file,
                        );
                        route.get(
                            "/dashboard/event/{event_id}/peserta/{reg_id}/bukti/{payment_id}",
                            event_participants::download_payment_proof,
                        );
                        route.get(
                            "/dashboard/event/{event_id}/peserta/{reg_id}/karya/{submission_id}",
                            event_participants::download_submission_file,
                        );
                    });

                    route.middleware(require_event_manager).group(|route| {
                        route.post(
                            "/dashboard/event/{event_id}/peserta/{reg_id}/batalkan",
                            event_participants::cancel,
                        );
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

                        route.get(
                            "/dashboard/event/{event_id}/kategori",
                            event_categories::index,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/kategori",
                            event_categories::store,
                        );
                        route.put(
                            "/dashboard/event/{event_id}/kategori/{cat_id}",
                            event_categories::update,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/kategori/{cat_id}/arsipkan",
                            event_categories::archive,
                        );
                        route.delete(
                            "/dashboard/event/{event_id}/kategori/{cat_id}",
                            event_categories::destroy,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/kategori/{cat_id}/gelombang",
                            event_categories::store_wave,
                        );
                        route.put(
                            "/dashboard/event/{event_id}/kategori/{cat_id}/gelombang/{wave_id}",
                            event_categories::update_wave,
                        );
                        route.delete(
                            "/dashboard/event/{event_id}/kategori/{cat_id}/gelombang/{wave_id}",
                            event_categories::destroy_wave,
                        );

                        route.get("/dashboard/event/{event_id}/form", event_forms::index);
                        route.post("/dashboard/event/{event_id}/form", event_forms::store);
                        route.put(
                            "/dashboard/event/{event_id}/form/{field_id}",
                            event_forms::update,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/form/{field_id}/geser",
                            event_forms::move_field,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/form/{field_id}/arsipkan",
                            event_forms::archive,
                        );

                        route.get(
                            "/dashboard/event/{event_id}/konten",
                            event_documents::konten_page,
                        );
                        route
                            .post(
                                "/dashboard/event/{event_id}/dokumen",
                                event_documents::store,
                            )
                            .middleware(LimitBody::megabytes(12));
                        route.get(
                            "/dashboard/event/{event_id}/dokumen/{doc_id}/unduh",
                            event_documents::download_app,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/dokumen/{doc_id}/arsipkan",
                            event_documents::archive,
                        );

                        route.post(
                            "/dashboard/event/{event_id}/pengumuman",
                            event_announcements::store,
                        );
                        route.put(
                            "/dashboard/event/{event_id}/pengumuman/{ann_id}",
                            event_announcements::update,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/pengumuman/{ann_id}/kirim-email",
                            event_announcements::send_email,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/pengumuman/{ann_id}/arsipkan",
                            event_announcements::archive,
                        );

                        route.get(
                            "/dashboard/event/{event_id}/tampilan",
                            event_branding::studio_page,
                        );
                        route.put(
                            "/dashboard/event/{event_id}/tampilan/draf",
                            event_branding::save_draft,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/tampilan/terbitkan",
                            event_branding::publish,
                        );
                        route.post(
                            "/dashboard/event/{event_id}/tampilan/kembalikan/{revision_id}",
                            event_branding::restore_revision,
                        );
                        route
                            .post(
                                "/dashboard/event/{event_id}/kategori/{cat_id}/gambar",
                                event_categories::upload_image,
                            )
                            .middleware(LimitBody::megabytes(3));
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
        route.get("/masuk", portal::participant_auth::show_masuk);
        route
            .post("/masuk", portal::participant_auth::login)
            .middleware(Throttle::per_minute(10).bucket("participant-login"));
        route
            .post("/daftar-akun", portal::participant_auth::signup)
            .middleware(Throttle::per_minute(6).bucket("participant-signup"));
        route.get("/lupa-sandi-peserta", portal::participant_auth::show_forgot);
        route
            .post("/lupa-sandi-peserta", portal::participant_auth::send_reset)
            .middleware(Throttle::per_minute(5).bucket("participant-reset"));
        route.get(
            "/reset-sandi-peserta/{token}",
            portal::participant_auth::show_reset,
        );
        route
            .post(
                "/reset-sandi-peserta/{token}",
                portal::participant_auth::reset,
            )
            .middleware(Throttle::per_minute(10).bucket("participant-reset-submit"));
        route.post("/keluar-peserta", portal::participant_auth::logout);
        route.get("/peserta", portal::peserta::show);
        route
            .post("/peserta/karya", portal::peserta::submit_karya)
            .middleware((
                Throttle::per_minute(15).bucket("participant-submission"),
                LimitBody::megabytes(12),
            ));
        route.get(
            "/peserta/karya/{submission_id}/berkas",
            portal::peserta::download_karya,
        );
        route
            .post(
                "/peserta/pembayaran/unggah-bukti",
                portal::peserta::upload_proof,
            )
            .middleware((
                Throttle::per_minute(10).bucket("participant-proof"),
                LimitBody::megabytes(6),
            ));
        route.get("/peserta/pembayaran/qris", portal::peserta::qris);
        route.get(
            "/peserta/pembayaran/{payment_id}/bukti",
            portal::peserta::download_proof,
        );
        route.get(
            "/peserta/dokumen/{doc_id}",
            portal::peserta::download_document,
        );
        route.get("/kategori/{slug}", portal::categories::show);
        route.get("/kategori/{slug}/daftar", portal::daftar::show);
        route
            .post("/kategori/{slug}/daftar", portal::daftar::store)
            .middleware((
                Throttle::per_minute(15).bucket("portal-register"),
                LimitBody::megabytes(18),
            ));
        route.get("/status/{status_token}", portal::status::show);
        route
            .post(
                "/status/{status_token}/aktifkan-akun",
                portal::status::activate_account,
            )
            .middleware(Throttle::per_minute(10).bucket("participant-activate"));
        route
            .post("/status/{status_token}/unggah-bukti", portal::status::upload_proof)
            .middleware((
                Throttle::per_minute(10).bucket("portal-proof-upload"),
                LimitBody::megabytes(6),
            ));
        route.get("/status/{status_token}/qris", portal::status::qris);
        route.get("/dokumen", portal::documents::index);
        route.get("/dokumen/{token}", portal::documents::download);
        route.get("/pengumuman", portal::announcements::index);
        route.get("/media/{token}", media::show_portal);
        route
            .post("/lapor", portal::reports::store)
            .middleware(Throttle::per_minute(5).bucket("event-report"));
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
