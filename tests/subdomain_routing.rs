use app::models::Event;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn two_subdomains_render_distinct_events(app: Application) -> laravel::Result<()> {
    create!(Event {
        subdomain: "arkadia",
        judul: "Arkadia Fest 2027",
        status: "terbit",
    })
    .await?;

    create!(Event {
        subdomain: "forumproduk",
        judul: "Forum Produk Nusantara",
        status: "terbit",
    })
    .await?;

    let arkadia = app
        .get("/")
        .header("host", "arkadia.ranavault.test")
        .await;
    arkadia.assert_ok();
    arkadia.assert_see("Arkadia Fest 2027");
    arkadia.assert_see(r#"<meta property="og:title" content="Arkadia Fest 2027">"#);
    arkadia.assert_dont_see("Forum Produk Nusantara");

    let forum = app
        .get("/")
        .header("host", "forumproduk.ranavault.test:8000")
        .await;
    forum.assert_ok();
    forum.assert_see("Forum Produk Nusantara");
    forum.assert_see(r#"<meta property="og:title" content="Forum Produk Nusantara">"#);
    forum.assert_dont_see("Arkadia Fest 2027");

    Ok(())
}

#[laravel::test]
async fn unknown_subdomain_returns_404(app: Application) {
    app.get("/")
        .header("host", "tidakada.ranavault.test")
        .await
        .assert_not_found();
}

#[laravel::test]
async fn draft_event_subdomain_returns_404(app: Application) -> laravel::Result<()> {
    create!(Event {
        subdomain: "drafrahasia",
        judul: "Event Draf",
        status: "draf",
    })
    .await?;

    app.get("/")
        .header("host", "drafrahasia.ranavault.test")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn platform_host_does_not_leak_event_portal(app: Application) -> laravel::Result<()> {
    create!(Event {
        subdomain: "arkadia",
        judul: "Arkadia Fest 2027",
        status: "terbit",
    })
    .await?;

    let response = app.get("/").header("host", "ranavault.test").await;
    response.assert_ok();
    response.assert_dont_see("Arkadia Fest 2027");

    Ok(())
}

#[laravel::test]
async fn multi_label_unknown_subdomain_returns_404(app: Application) {
    app.get("/")
        .header("host", "a.b.ranavault.test")
        .await
        .assert_not_found();
}

#[laravel::test]
async fn platform_auth_routes_return_404_on_event_subdomain(app: Application) -> laravel::Result<()> {
    create!(Event {
        subdomain: "arkadia",
        judul: "Arkadia Fest 2027",
        status: "terbit",
    })
    .await?;

    app.post("/daftar")
        .header("host", "arkadia.ranavault.test")
        .json(json!({
            "name": "Wrong Host",
            "email": "wrong@kampus.test",
            "password": "Password123!"
        }))
        .await
        .assert_not_found();

    app.post("/masuk")
        .header("host", "arkadia.ranavault.test")
        .json(json!({
            "email": "wrong@kampus.test",
            "password": "Password123!"
        }))
        .await
        .assert_not_found();

    Ok(())
}
