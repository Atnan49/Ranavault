use app::actions::auth::{AuthError, link_or_create_google_user};
use app::models::{SocialAccount, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn email_signup_and_login_creates_session(app: Application) -> laravel::Result<()> {
    let signup = app
        .post("/daftar")
        .header("host", "ranavault.test")
        .form([
            ("name", "Alya Kirana"),
            ("email", "alya@kampus.test"),
            ("password", "Password123!"),
            ("password_confirmation", "Password123!"),
        ])
        .await;
    signup.assert_redirect_to("/dashboard");

    let user = User::first_where(User::email.eq("alya@kampus.test"))
        .await?
        .expect("user created");
    assert!(user.password.is_some());

    let login = app
        .post("/masuk")
        .header("host", "ranavault.test")
        .form([
            ("email", "alya@kampus.test"),
            ("password", "Password123!"),
        ])
        .await;
    login.assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn platform_session_cookie_is_not_wildcard(app: Application) -> laravel::Result<()> {
    let signup = app
        .post("/daftar")
        .header("host", "ranavault.test")
        .form([
            ("name", "Rizky"),
            ("email", "rizky@kampus.test"),
            ("password", "Password123!"),
            ("password_confirmation", "Password123!"),
        ])
        .await;
    signup.assert_redirect_to("/dashboard");

    let set_cookies: Vec<&str> = signup
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    assert!(!set_cookies.is_empty(), "expected at least one session cookie");
    for cookie in set_cookies {
        let lower = cookie.to_ascii_lowercase();
        assert!(
            !lower.contains("domain="),
            "session cookie must be host-only without Domain attribute: {cookie}"
        );
    }

    Ok(())
}

#[laravel::test]
async fn google_oauth_creates_new_verified_user(_app: Application) -> laravel::Result<()> {
    let user = link_or_create_google_user("baru@kampus.test", "Alya Baru", "g-101").await?;
    assert!(user.email_verified_at.is_some());
    assert!(user.password.is_none());

    let linked = SocialAccount::first_where(
        SocialAccount::provider.eq("google") & SocialAccount::provider_user_id.eq("g-101"),
    )
    .await?;
    assert_eq!(linked.expect("social account exists").user_id, user.id);

    Ok(())
}

#[laravel::test]
async fn google_oauth_links_verified_existing_user(_app: Application) -> laravel::Result<()> {
    let existing = create!(User {
        name: "Dewi",
        email: "dewi@kampus.test",
        email_verified_at: Some(laravel::now()),
        password: "Password123!",
    })
    .await?;

    let linked_user = link_or_create_google_user("DEWI@kampus.test", "Dewi", "g-202").await?;
    assert_eq!(linked_user.id, existing.id);

    let account = SocialAccount::first_where(
        SocialAccount::provider.eq("google") & SocialAccount::provider_user_id.eq("g-202"),
    )
    .await?;
    assert_eq!(account.expect("social account linked").user_id, existing.id);

    Ok(())
}

#[laravel::test]
async fn google_oauth_rejects_unverified_existing_user(_app: Application) -> laravel::Result<()> {
    create!(User {
        name: "Yoga",
        email: "yoga@kampus.test",
        email_verified_at: None::<laravel::time::Timestamp>,
        password: "Password123!",
    })
    .await?;

    let result = link_or_create_google_user("yoga@kampus.test", "Yoga", "g-303").await;
    assert!(matches!(result, Err(AuthError::UnverifiedEmailConflict)));

    let account = SocialAccount::first_where(
        SocialAccount::provider.eq("google") & SocialAccount::provider_user_id.eq("g-303"),
    )
    .await?;
    assert!(account.is_none());

    Ok(())
}
