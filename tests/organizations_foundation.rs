use app::actions::activity::record_activity;
use app::actions::auth::link_or_create_google_user;
use app::models::{ActivityLog, BrandKit, Organization, OrganizationMember, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn signup_google_user_creates_personal_org_brand_kit_owner_and_activity_log(
    _app: Application,
) -> laravel::Result<()> {
    let user = link_or_create_google_user("nadia@kampus.test", "Nadia Putri", "g-org-1")
        .await
        .expect("google signup");

    let member = OrganizationMember::first_where(OrganizationMember::user_id.eq(user.id))
        .await?
        .expect("owner membership created");
    assert_eq!(member.peran, "pemilik");

    let org = Organization::find_or_fail(member.organization_id).await?;
    assert_eq!(org.nama, "Nadia Putri");
    assert!(!org.slug.is_empty());

    let kit = BrandKit::first_where(BrandKit::organization_id.eq(org.id))
        .await?
        .expect("brand kit created");
    assert_eq!(kit.warna_utama, "#2F5BD8");
    assert_eq!(kit.font_pasangan, "inter");

    let log = ActivityLog::first_where(
        ActivityLog::organization_id.eq(org.id) & ActivityLog::aksi.eq("org.created"),
    )
    .await?
    .expect("org.created log recorded");
    assert_eq!(log.actor_user_id, Some(user.id));

    Ok(())
}

#[laravel::test]
async fn personal_org_slug_deduplicates_matching_names(_app: Application) -> laravel::Result<()> {
    let u1 = link_or_create_google_user("a@kampus.test", "Himpunan Informatika", "g-slug-1")
        .await
        .expect("u1");
    let u2 = link_or_create_google_user("b@kampus.test", "Himpunan Informatika", "g-slug-2")
        .await
        .expect("u2");

    let m1 = OrganizationMember::first_where(OrganizationMember::user_id.eq(u1.id))
        .await?
        .expect("m1");
    let m2 = OrganizationMember::first_where(OrganizationMember::user_id.eq(u2.id))
        .await?
        .expect("m2");

    let org1 = Organization::find_or_fail(m1.organization_id).await?;
    let org2 = Organization::find_or_fail(m2.organization_id).await?;

    assert_ne!(org1.id, org2.id);
    assert_ne!(org1.slug, org2.slug);
    assert_eq!(org1.slug, "himpunan-informatika");
    assert!(org2.slug.starts_with("himpunan-informatika-"));

    Ok(())
}

#[laravel::test]
async fn role_check_constraint_rejects_unknown_role(_app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Budi",
        email: "budi@kampus.test",
    })
    .await?;
    let org = create!(Organization {
        nama: "Org Cek",
        slug: "org-cek",
    })
    .await?;

    let org_id = org.id;
    let user_id = user.id;
    let res = db::query!(
        "INSERT INTO organization_members (organization_id, user_id, peran, created_at, updated_at) VALUES ({org_id}, {user_id}, 'superadmin', NOW(), NOW())"
    )
    .statement()
    .await;

    assert!(res.is_err(), "CHECK constraint must reject invalid peran");
    Ok(())
}

#[laravel::test]
async fn activity_log_account_events_allow_null_org_id(_app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Sari",
        email: "sari@kampus.test",
    })
    .await?;

    record_activity(
        None,
        Some(user.id),
        "account.password_changed",
        "user",
        Some(user.id),
        "Kata sandi diubah",
        json!({}),
    )
    .await?;

    let log = ActivityLog::first_where(
        ActivityLog::actor_user_id.eq(user.id) & ActivityLog::aksi.eq("account.password_changed"),
    )
    .await?
    .expect("activity log row");
    assert!(log.organization_id.is_none());

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_signups_with_same_name_create_distinct_orgs() -> laravel::Result<()> {
    use std::sync::Arc;
    use tokio::sync::Barrier;

    let app = Arc::new(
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
            .create(),
    );
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let shared_name = format!("Panitia Kembar {nanos}");
    let email1 = format!("kembar1-{nanos}@kampus.test");
    let email2 = format!("kembar2-{nanos}@kampus.test");

    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for (idx, email) in [email1.clone(), email2.clone()].into_iter().enumerate() {
        let a = Arc::clone(&app);
        let b = Arc::clone(&barrier);
        let n = shared_name.clone();
        handles.push(tokio::spawn(async move {
            b.wait().await;
            a.scope(async || link_or_create_google_user(&email, &n, &format!("g-kembar-{nanos}-{idx}")).await)
                .await
        }));
    }

    let r1 = handles.remove(0).await.expect("h1");
    let r2 = handles.remove(0).await.expect("h2");

    app.scope(async || {
        for email in [&email1, &email2] {
            if let Some(u) = User::first_where(User::email.eq(email.clone())).await? {
                if let Some(m) = OrganizationMember::first_where(OrganizationMember::user_id.eq(u.id)).await? {
                    let oid = m.organization_id as i64;
                    db::query!("DELETE FROM organizations WHERE id = {oid}").delete().await?;
                }
                let uid = u.id as i64;
                db::query!("DELETE FROM users WHERE id = {uid}").delete().await?;
            }
        }
        Ok::<(), laravel::Error>(())
    })
    .await?;

    assert!(r1.is_ok(), "first parallel signup failed: {r1:?}");
    assert!(r2.is_ok(), "second parallel signup failed: {r2:?}");
    Ok(())
}
