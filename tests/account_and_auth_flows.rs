use app::models::{ActivityLog, BrandKit, OrganizationMember, User};
use laravel::auth::social::{self, Provider};
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn signup_creates_personal_org_logs_in_redirects_and_queues_verification_email(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

    let res = app
        .post("/daftar")
        .header("host", "ranavault.test")
        .form([
            ("name", "Nadia Panitia"),
            ("email", "nadia@kampus.test"),
            ("password", "Password123!"),
            ("password_confirmation", "Password123!"),
        ])
        .await;
    res.assert_redirect_to("/dashboard");

    let user = User::first_where(User::email.eq("nadia@kampus.test"))
        .await?
        .expect("user created");
    assert!(user.email_verified_at.is_none());

    let member = OrganizationMember::first_where(OrganizationMember::user_id.eq(user.id))
        .await?
        .expect("personal org owner created");
    assert_eq!(member.peran, "pemilik");
    assert!(
        BrandKit::first_where(BrandKit::organization_id.eq(member.organization_id))
            .await?
            .is_some()
    );

    mail.assert_queued_to::<VerificationEmail>(&user);
    Ok(())
}

#[laravel::test]
async fn login_redirect_honors_intended_url(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Raka",
        email: "raka@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "Password123!",
    })
    .await?;

    let guest = app
        .get("/dashboard/akun")
        .header("host", "ranavault.test")
        .await;
    guest.assert_redirect_to("/masuk");

    let login = app
        .post("/masuk")
        .header("host", "ranavault.test")
        .with_cookies_from(&guest)
        .form([("email", user.email.as_str()), ("password", "Password123!")])
        .await;
    login.assert_redirect_to("/dashboard/akun");

    Ok(())
}

#[laravel::test]
async fn google_callback_http_handles_verified_unverified_and_conflict(
    app: Application,
) -> laravel::Result<()> {
    // 1. Verified new user -> creates personal org and redirects to /dashboard
    let _social = social::fake().with(
        Provider::new("google"),
        social::User::fake("g-http-1")
            .name("Alya Google")
            .verified_email("alya.google@kampus.test"),
    );

    let ok_res = app
        .get("/auth/google/callback")
        .header("host", "ranavault.test")
        .await;
    ok_res.assert_redirect_to("/dashboard");
    let created = User::first_where(User::email.eq("alya.google@kampus.test"))
        .await?
        .expect("google user created");
    assert!(
        OrganizationMember::first_where(OrganizationMember::user_id.eq(created.id))
            .await?
            .is_some()
    );

    // 2. Unverified Google email -> redirects back to /masuk with status/error
    let _social_unv = social::fake().with(
        Provider::new("google"),
        social::User::fake("g-http-2")
            .name("Unverified")
            .unverified_email("unv@kampus.test"),
    );
    let unv_res = app
        .get("/auth/google/callback")
        .header("host", "ranavault.test")
        .await;
    unv_res.assert_redirect_to("/masuk");
    assert!(
        User::first_where(User::email.eq("unv@kampus.test"))
            .await?
            .is_none()
    );

    // 3. Conflict with existing unverified local email -> redirects to /masuk, no link created
    create!(User {
        name: "Local Unv",
        email: "conflict@kampus.test",
        email_verified_at: None::<laravel::time::Timestamp>,
        password: "Password123!",
    })
    .await?;
    let _social_conflict = social::fake().with(
        Provider::new("google"),
        social::User::fake("g-http-3")
            .name("Local Unv")
            .verified_email("conflict@kampus.test"),
    );
    let conflict_res = app
        .get("/auth/google/callback")
        .header("host", "ranavault.test")
        .await;
    conflict_res.assert_redirect_to("/masuk");

    Ok(())
}

#[laravel::test]
async fn forgot_password_returns_uniform_status_and_resets_password(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User {
        name: "Dewi",
        email: "dewi@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "OldPassword123!",
    })
    .await?;

    let known = app
        .post("/lupa-sandi")
        .header("host", "ranavault.test")
        .form([("email", "dewi@kampus.test")])
        .await;
    known.assert_redirect();

    let unknown = app
        .post("/lupa-sandi")
        .header("host", "ranavault.test")
        .form([("email", "tidakada@kampus.test")])
        .await;
    unknown.assert_redirect();

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();

    app.post("/reset-sandi")
        .header("host", "ranavault.test")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "NewPassword123!"),
            ("password_confirmation", "NewPassword123!"),
        ])
        .await
        .assert_redirect_to("/masuk");

    let login_old = app
        .post("/masuk")
        .header("host", "ranavault.test")
        .form([("email", "dewi@kampus.test"), ("password", "OldPassword123!")])
        .await;
    login_old.assert_invalid(&["email"]);

    let login_new = app
        .post("/masuk")
        .header("host", "ranavault.test")
        .form([("email", "dewi@kampus.test"), ("password", "NewPassword123!")])
        .await;
    login_new.assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn email_change_requires_current_password_for_password_users(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User {
        name: "Bima",
        email: "bima@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "Password123!",
    })
    .await?;

    // Missing current_password -> rejected, email unchanged
    let missing_pw = app
        .put("/dashboard/akun/profil")
        .header("host", "ranavault.test")
        .acting_as(&user)
        .json(json!({
            "name": "Bima Baru",
            "email": "bima.baru@kampus.test"
        }))
        .await;
    missing_pw.assert_status(422);
    assert_eq!(User::find_or_fail(user.id).await?.email, "bima@kampus.test");

    // Wrong current_password -> rejected
    let wrong_pw = app
        .put("/dashboard/akun/profil")
        .header("host", "ranavault.test")
        .acting_as(&user)
        .json(json!({
            "name": "Bima Baru",
            "email": "bima.baru@kampus.test",
            "current_password": "SalahPassword!"
        }))
        .await;
    wrong_pw.assert_status(422);
    assert_eq!(User::find_or_fail(user.id).await?.email, "bima@kampus.test");

    // Valid current_password -> updates email, resets email_verified_at, sends verification
    let ok = app
        .put("/dashboard/akun/profil")
        .header("host", "ranavault.test")
        .acting_as(&user)
        .json(json!({
            "name": "Bima Baru",
            "email": "bima.baru@kampus.test",
            "current_password": "Password123!"
        }))
        .await;
    ok.assert_redirect();

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.email, "bima.baru@kampus.test");
    assert!(updated.email_verified_at.is_none());
    mail.assert_queued_to::<VerificationEmail>(&updated);

    // Google-only user (password = None) can change email without current_password
    let google_user = create!(User {
        name: "Gina Google",
        email: "gina@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: None::<PasswordHash>,
    })
    .await?;
    let g_ok = app
        .put("/dashboard/akun/profil")
        .header("host", "ranavault.test")
        .acting_as(&google_user)
        .json(json!({
            "name": "Gina Updated",
            "email": "gina.new@kampus.test"
        }))
        .await;
    g_ok.assert_redirect();
    assert_eq!(
        User::find_or_fail(google_user.id).await?.email,
        "gina.new@kampus.test"
    );

    Ok(())
}

#[laravel::test]
async fn update_password_and_revoke_other_sessions_log_with_null_org_id(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User {
        name: "Tari",
        email: "tari@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "OldPassword123!",
        remember_token: Some(laravel::auth::RememberToken::from("old-remember-token".to_owned())),
    })
    .await?;

    let uid = user.id as i64;
    db::query!(
        "INSERT INTO sessions (id, user_id, ip_address, user_agent, payload, last_activity) VALUES ('other-device-1', {uid}, '127.0.0.1', 'test', 'payload', NOW())"
    )
    .statement()
    .await?;

    app.put("/dashboard/akun/sandi")
        .header("host", "ranavault.test")
        .acting_as(&user)
        .form([
            ("current_password", "OldPassword123!"),
            ("password", "NewPassword456!"),
            ("password_confirmation", "NewPassword456!"),
        ])
        .await
        .assert_redirect();

    app.post("/dashboard/akun/keluar-perangkat-lain")
        .header("host", "ranavault.test")
        .acting_as(&user)
        .await
        .assert_redirect();

    let other_sessions = db::query!("SELECT COUNT(*) AS cnt FROM sessions WHERE id = 'other-device-1'")
        .select_one()
        .await?
        .expect("count row");
    let cnt: i64 = other_sessions.try_get("cnt")?;
    assert_eq!(cnt, 0);

    let rt_row = db::query!("SELECT remember_token FROM users WHERE id = {uid}")
        .select_one()
        .await?
        .expect("user row");
    let new_token: Option<String> = rt_row.try_get("remember_token")?;
    assert_ne!(new_token.as_deref(), Some("old-remember-token"));

    let pw_log = ActivityLog::first_where(
        ActivityLog::actor_user_id.eq(user.id) & ActivityLog::aksi.eq("account.password_changed"),
    )
    .await?
    .expect("password log");
    assert!(pw_log.organization_id.is_none());

    let rev_log = ActivityLog::first_where(
        ActivityLog::actor_user_id.eq(user.id) & ActivityLog::aksi.eq("account.sessions_revoked"),
    )
    .await?
    .expect("sessions revoked log");
    assert!(rev_log.organization_id.is_none());

    Ok(())
}

#[laravel::test]
async fn intended_rejects_backslash_and_protocol_relative_open_redirects(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User {
        name: "Safe Redirect",
        email: "safe@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "Password123!",
    })
    .await?;

    for bad in [r"/\evil.com", "//evil.com", "https://evil.com", "/dashboard\r\nfoo"] {
        let encoded = bad
            .replace('\\', "%5C")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        let page = app
            .get(&format!("/masuk?intended={encoded}"))
            .header("host", "ranavault.test")
            .await;
        page.assert_ok();

        let login = app
            .post("/masuk")
            .header("host", "ranavault.test")
            .with_cookies_from(&page)
            .form([("email", user.email.as_str()), ("password", "Password123!")])
            .await;
        login.assert_redirect_to("/dashboard");
    }

    Ok(())
}

#[laravel::test]
async fn authenticated_user_hitting_masuk_redirects_to_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User {
        name: "Sudah Masuk",
        email: "home-redirect@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "Password123!",
    })
    .await?;

    let res = app
        .get("/masuk")
        .header("host", "ranavault.test")
        .acting_as(&user)
        .await;
    res.assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn reset_password_logs_activity_and_invalid_token_uses_indonesian_error(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User {
        name: "Reset Log",
        email: "resetlog@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "OldPassword123!",
    })
    .await?;

    let bad = app
        .post("/reset-sandi")
        .header("host", "ranavault.test")
        .json(json!({
            "token": "invalid-token-123",
            "email": user.email.as_str(),
            "password": "NewPassword123!",
            "password_confirmation": "NewPassword123!"
        }))
        .await;
    bad.assert_status(422);
    assert!(
        bad.text().contains("tidak valid"),
        "expected Indonesian error message, got: {}",
        bad.text()
    );

    app.post("/lupa-sandi")
        .header("host", "ranavault.test")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let emails = mail.queued::<ResetPasswordEmail>();
    let token = emails[0].mailable().token.clone();

    app.post("/reset-sandi")
        .header("host", "ranavault.test")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "NewPassword123!"),
            ("password_confirmation", "NewPassword123!"),
        ])
        .await
        .assert_redirect_to("/masuk");

    let log = ActivityLog::first_where(
        ActivityLog::actor_user_id.eq(user.id) & ActivityLog::aksi.eq("account.password_changed"),
    )
    .await?
    .expect("password reset activity log");
    assert!(log.organization_id.is_none());

    Ok(())
}

#[laravel::test]
async fn forgot_password_is_throttled_after_five_requests(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    for i in 0..5 {
        let res = app
            .post("/lupa-sandi")
            .header("host", "ranavault.test")
            .form([("email", "throttle@kampus.test")])
            .await;
        assert!(
            res.status().as_u16() == 302 || res.status().as_u16() == 303,
            "request {i} should succeed, got {}",
            res.status()
        );
    }

    let throttled = app
        .post("/lupa-sandi")
        .header("host", "ranavault.test")
        .form([("email", "throttle@kampus.test")])
        .await;
    assert_eq!(throttled.status().as_u16(), 429);

    Ok(())
}
