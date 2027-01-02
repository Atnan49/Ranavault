use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use app::actions::activity::record_activity;
use app::models::{Event, Organization, OrganizationMember, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::sync::Barrier;

fn unique_tag(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{prefix}-{nanos}")
}

fn non_tx_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
            ("QUEUE_CONNECTION", "database"),
            ("MAIL_MAILER", "log"),
            ("DB_MAX_CONNECTIONS", "30"),
            ("INERTIA_SSR", "false"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .create()
}

async fn make_org_with_member(
    name: &str,
    slug: &str,
    user: &User,
    role: &str,
) -> laravel::Result<(Organization, OrganizationMember)> {
    let org = create!(Organization { nama: name, slug }).await?;
    let member = create!(OrganizationMember {
        organization_id: org.id,
        user_id: user.id,
        peran: role,
    })
    .await?;
    Ok((org, member))
}

#[laravel::test]
async fn owner_a_cannot_read_or_mutate_org_b_data(app: Application) -> laravel::Result<()> {
    let owner_a = create!(User::factory() { name: "Owner A", email: "ownera@kampus.test" }).await?;
    let owner_b = create!(User::factory() { name: "Owner B", email: "ownerb@kampus.test" }).await?;

    let (org_a, _) = make_org_with_member("Org A", "org-a", &owner_a, "pemilik").await?;
    let (org_b, member_b) = make_org_with_member("Org B", "org-b", &owner_b, "pemilik").await?;

    create!(Event {
        organization_id: org_a.id,
        subdomain: "event-org-a",
        judul: "Event Milik A",
        status: "terbit",
    })
    .await?;
    create!(Event {
        organization_id: org_b.id,
        subdomain: "event-org-b",
        judul: "Event Rahasia B",
        status: "terbit",
    })
    .await?;
    record_activity(
        Some(org_b.id),
        Some(owner_b.id),
        "org.updated",
        "organization",
        Some(org_b.id),
        "Catatan rahasia milik Org B",
        json!({}),
    )
    .await?;

    // Owner A cannot switch active org to Org B
    app.post("/dashboard/organisasi-aktif")
        .header("host", "ranavault.test")
        .acting_as(&owner_a)
        .json(json!({ "organization_id": org_b.id }))
        .await
        .assert_forbidden();

    // Owner A's dashboard shows only Event A, never Event B
    let dash = app
        .get("/dashboard")
        .header("host", "ranavault.test")
        .acting_as(&owner_a)
        .await;
    dash.assert_ok();
    dash.assert_see("Event Milik A");
    dash.assert_dont_see("Event Rahasia B");

    // Owner A's organization page never leaks Org B activity logs
    let org_page = app
        .get("/dashboard/organisasi")
        .header("host", "ranavault.test")
        .acting_as(&owner_a)
        .await;
    org_page.assert_ok();
    org_page.assert_dont_see("Catatan rahasia milik Org B");

    // Owner A cannot mutate or remove Org B's member
    app.put(&format!("/dashboard/organisasi/anggota/{}/peran", member_b.id))
        .header("host", "ranavault.test")
        .acting_as(&owner_a)
        .json(json!({ "peran": "verifikator" }))
        .await
        .assert_not_found();

    app.delete(&format!("/dashboard/organisasi/anggota/{}", member_b.id))
        .header("host", "ranavault.test")
        .acting_as(&owner_a)
        .await
        .assert_not_found();

    assert_eq!(OrganizationMember::find_or_fail(member_b.id).await?.peran, "pemilik");
    Ok(())
}

#[laravel::test]
async fn non_owner_roles_cannot_access_organization_management(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() { name: "Owner", email: "owner@kampus.test" }).await?;
    let (org, _) = make_org_with_member("Org RBAC", "org-rbac", &owner, "pemilik").await?;

    for (idx, role) in ["admin_event", "verifikator", "petugas_check_in"]
        .into_iter()
        .enumerate()
    {
        let member_user = create!(User::factory() {
            name: role,
            email: format!("role-{idx}@kampus.test"),
        })
        .await?;
        create!(OrganizationMember {
            organization_id: org.id,
            user_id: member_user.id,
            peran: role,
        })
        .await?;

        app.get("/dashboard")
            .header("host", "ranavault.test")
            .acting_as(&member_user)
            .await
            .assert_ok();

        app.get("/dashboard/organisasi")
            .header("host", "ranavault.test")
            .acting_as(&member_user)
            .await
            .assert_forbidden();

        app.put("/dashboard/organisasi/profil")
            .header("host", "ranavault.test")
            .acting_as(&member_user)
            .json(json!({
                "nama": "Hacked",
                "slug": "hacked"
            }))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn removed_member_stale_session_falls_back_without_leak(
    app: Application,
) -> laravel::Result<()> {
    let owner_b = create!(User::factory() { name: "Owner B2", email: "ob2@kampus.test" }).await?;
    let member = create!(User::factory() { name: "Anggota", email: "anggota@kampus.test" }).await?;

    let (org_a, member_a) = make_org_with_member("Org A2", "org-a2", &member, "pemilik").await?;
    let (org_b, _) = make_org_with_member("Org B2", "org-b2", &owner_b, "pemilik").await?;
    let member_b = create!(OrganizationMember {
        organization_id: org_b.id,
        user_id: member.id,
        peran: "admin_event",
    })
    .await?;

    create!(Event {
        organization_id: org_a.id,
        subdomain: "ev-a2",
        judul: "Event Aman A2",
        status: "terbit",
    })
    .await?;
    create!(Event {
        organization_id: org_b.id,
        subdomain: "ev-b2",
        judul: "Event Terlarang B2",
        status: "terbit",
    })
    .await?;

    // Switch active org to Org B
    let switch = app
        .post("/dashboard/organisasi-aktif")
        .header("host", "ranavault.test")
        .acting_as(&member)
        .json(json!({ "organization_id": org_b.id }))
        .await;
    switch.assert_redirect();

    // Remove member from Org B
    let mb_id = member_b.id;
    db::query!("DELETE FROM organization_members WHERE id = {mb_id}")
        .delete()
        .await?;

    // Stale session pointing to Org B must fall back to Org A without leaking Org B data
    let dash = app
        .get("/dashboard")
        .header("host", "ranavault.test")
        .with_cookies_from(&switch)
        .acting_as(&member)
        .await;
    dash.assert_ok();
    dash.assert_see("Event Aman A2");
    dash.assert_dont_see("Event Terlarang B2");

    // Removing the last remaining membership -> 403 Forbidden
    let ma_id = member_a.id;
    db::query!("DELETE FROM organization_members WHERE id = {ma_id}")
        .delete()
        .await?;
    app.get("/dashboard")
        .header("host", "ranavault.test")
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_demotion_of_last_two_owners_keeps_one() -> laravel::Result<()> {
    let app = Arc::new(non_tx_app());
    let tag = unique_tag("two-owners");

    let (org_id, u1, u2, m1_id, m2_id) = app
        .scope(async || {
            let org = create!(Organization {
                nama: "Org Dua Pemilik",
                slug: &tag,
            })
            .await?;
            let u1 = create!(User::factory() {
                name: "Pemilik 1",
                email: format!("{tag}-1@kampus.test"),
            })
            .await?;
            let u2 = create!(User::factory() {
                name: "Pemilik 2",
                email: format!("{tag}-2@kampus.test"),
            })
            .await?;
            let m1 = create!(OrganizationMember {
                organization_id: org.id,
                user_id: u1.id,
                peran: "pemilik",
            })
            .await?;
            let m2 = create!(OrganizationMember {
                organization_id: org.id,
                user_id: u2.id,
                peran: "pemilik",
            })
            .await?;
            Ok::<(u64, User, User, u64, u64), laravel::Error>((org.id, u1, u2, m1.id, m2.id))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(2));
    let b1 = Arc::clone(&barrier);
    let b2 = Arc::clone(&barrier);
    let a1 = Arc::clone(&app);
    let a2 = Arc::clone(&app);
    let u1_clone = u1.clone();
    let u2_clone = u2.clone();

    let h1 = tokio::spawn(async move {
        b1.wait().await;
        a1.put(&format!("/dashboard/organisasi/anggota/{m1_id}/peran"))
            .header("host", "ranavault.test")
            .acting_as(&u1_clone)
            .json(json!({ "peran": "admin_event" }))
            .await
            .status()
            .as_u16()
    });
    let h2 = tokio::spawn(async move {
        b2.wait().await;
        a2.put(&format!("/dashboard/organisasi/anggota/{m2_id}/peran"))
            .header("host", "ranavault.test")
            .acting_as(&u2_clone)
            .json(json!({ "peran": "admin_event" }))
            .await
            .status()
            .as_u16()
    });

    let c1 = h1.await.expect("h1");
    let c2 = h2.await.expect("h2");

    let owners_left = app
        .scope(async || {
            let count = OrganizationMember::query()
                .filter(
                    OrganizationMember::organization_id.eq(org_id)
                        & OrganizationMember::peran.eq("pemilik"),
                )
                .count()
                .await?;
            let u1_id = u1.id as i64;
            let u2_id = u2.id as i64;
            db::query!("DELETE FROM organizations WHERE id = {org_id}").delete().await?;
            db::query!("DELETE FROM users WHERE id IN ({u1_id}, {u2_id})").delete().await?;
            Ok::<u64, laravel::Error>(count)
        })
        .await?;

    let mut codes = [c1, c2];
    codes.sort();
    assert!(
        (codes[0] == 200 || codes[0] == 302 || codes[0] == 303)
            && (codes[1] == 409 || codes[1] == 422),
        "expected one success and one 409/422 conflict, got {codes:?}"
    );
    assert_eq!(owners_left, 1);

    Ok(())
}

#[laravel::test]
async fn org_owner_activity_log_excludes_other_members_account_events(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() { name: "Owner Log", email: "ownerlog@kampus.test" }).await?;
    let member = create!(User::factory() { name: "Member Log", email: "memberlog@kampus.test" }).await?;
    let (org, _) = make_org_with_member("Org Log", "org-log", &owner, "pemilik").await?;
    create!(OrganizationMember {
        organization_id: org.id,
        user_id: member.id,
        peran: "verifikator",
    })
    .await?;

    record_activity(
        None,
        Some(member.id),
        "account.password_changed",
        "user",
        Some(member.id),
        "Rahasia perubahan sandi anggota",
        json!({}),
    )
    .await?;

    let page = app
        .get("/dashboard/organisasi")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .await;
    page.assert_ok();
    page.assert_dont_see("Rahasia perubahan sandi anggota");

    Ok(())
}

#[laravel::test]
async fn tahap2_routes_return_404_on_event_subdomain(app: Application) -> laravel::Result<()> {
    app::testing::create_test_event("arkadia", "Arkadia Fest", "terbit").await?;

    for path in [
        "/lupa-sandi",
        "/reset-sandi/tok",
        "/verifikasi-email",
        "/undangan/kode123",
        "/dashboard",
        "/dashboard/organisasi",
        "/dashboard/akun",
    ] {
        app.get(path)
            .header("host", "arkadia.ranavault.test")
            .await
            .assert_not_found();
    }

    // Tahap 4B: /masuk on event subdomain is the isolated participant portal page, not organizer Auth/Masuk.
    let portal_masuk = app
        .get("/masuk")
        .header("host", "arkadia.ranavault.test")
        .await;
    portal_masuk.assert_ok();
    assert!(!portal_masuk.text().contains("Auth\\/Masuk"));
    assert!(portal_masuk.text().contains("Pendaftaran tanpa akun"));

    Ok(())
}

#[laravel::test]
async fn account_page_shares_org_props_for_member_and_allows_zero_org_user(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        name: "Akun Owner",
        email: "akun-owner@kampus.test",
    })
    .await?;
    make_org_with_member("Org Akun Saya", "org-akun-saya", &owner, "pemilik").await?;

    let with_org = app
        .get("/dashboard/akun")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .await;
    with_org.assert_ok();
    with_org.assert_see("Org Akun Saya");

    let orphan = create!(User::factory() {
        name: "Orphan User",
        email: "orphan@kampus.test",
    })
    .await?;
    app.get("/dashboard/akun")
        .header("host", "ranavault.test")
        .acting_as(&orphan)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn inertia_last_owner_demotion_returns_redirect_with_error(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        name: "Solo Owner",
        email: "solo-owner@kampus.test",
    })
    .await?;
    let (_org, member) = make_org_with_member("Org Solo", "org-solo", &owner, "pemilik").await?;

    let res = app
        .put(&format!("/dashboard/organisasi/anggota/{}/peran", member.id))
        .header("host", "ranavault.test")
        .header("x-inertia", "true")
        .acting_as(&owner)
        .form([("peran", "admin_event")])
        .await;
    res.assert_redirect();
    assert_eq!(OrganizationMember::find_or_fail(member.id).await?.peran, "pemilik");

    Ok(())
}

#[laravel::test]
async fn switch_org_from_org_page_to_non_owner_redirects_to_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Multi Org User",
        email: "multiorg@kampus.test",
    })
    .await?;
    let (_org_a, _) = make_org_with_member("Org Pemilik", "org-switch-a", &user, "pemilik").await?;
    let (org_b, _) = make_org_with_member("Org Verifikator", "org-switch-b", &user, "verifikator").await?;

    let res = app
        .post("/dashboard/organisasi-aktif")
        .header("host", "ranavault.test")
        .header("referer", "http://ranavault.test/dashboard/organisasi")
        .acting_as(&user)
        .form([("organization_id", org_b.id.to_string().as_str())])
        .await;
    res.assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn unchanged_member_role_skips_activity_log(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        name: "Owner Same",
        email: "ownersame@kampus.test",
    })
    .await?;
    let member_user = create!(User::factory() {
        name: "Member Same",
        email: "membersame@kampus.test",
    })
    .await?;
    let (org, _) = make_org_with_member("Org Same Role", "org-same-role", &owner, "pemilik").await?;
    let member = create!(OrganizationMember {
        organization_id: org.id,
        user_id: member_user.id,
        peran: "verifikator",
    })
    .await?;

    let res = app
        .put(&format!("/dashboard/organisasi/anggota/{}/peran", member.id))
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .form([("peran", "verifikator")])
        .await;
    res.assert_redirect();

    let count = app::models::ActivityLog::query()
        .filter(
            app::models::ActivityLog::organization_id.eq(org.id)
                & app::models::ActivityLog::aksi.eq("member.role_updated"),
        )
        .count()
        .await?;
    assert_eq!(count, 0);

    Ok(())
}

#[laravel::test]
async fn org_profile_and_brand_kit_enforce_max_lengths(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        name: "Owner Len",
        email: "ownerlen@kampus.test",
    })
    .await?;
    make_org_with_member("Org Len", "org-len", &owner, "pemilik").await?;

    let long_info = "a".repeat(2001);
    let info_res = app
        .put("/dashboard/organisasi/profil")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .json(json!({
            "nama": "Org Len",
            "slug": "org-len",
            "info_pembayaran": long_info,
        }))
        .await;
    info_res.assert_status(422);

    let long_name = "b".repeat(256);
    let brand_res = app
        .put("/dashboard/organisasi/identitas")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .json(json!({
            "nama_penyelenggara": long_name,
            "warna_utama": "#2F5BD8",
            "font_pasangan": "inter",
        }))
        .await;
    brand_res.assert_status(422);

    Ok(())
}
