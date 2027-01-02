use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) -> laravel::Result<()> {
    let page = app.get("/").header("host", "ranavault.test").await;
    page.assert_ok();
    page.assert_see("Welcome");
    Ok(())
}

#[laravel::test]
async fn legal_pages_render_on_app_domain_and_404_on_subdomain(
    app: Application,
) -> laravel::Result<()> {
    app::testing::create_test_event("arkadia", "Arkadia Fest", "terbit").await?;

    let syarat = app.get("/syarat").header("host", "ranavault.test").await;
    syarat.assert_ok();
    syarat.assert_see(r"Legal\/Syarat");

    let privasi = app.get("/privasi").header("host", "ranavault.test").await;
    privasi.assert_ok();
    privasi.assert_see(r"Legal\/Privasi");

    let pengembalian = app.get("/pengembalian").header("host", "ranavault.test").await;
    pengembalian.assert_ok();
    pengembalian.assert_see(r"Legal\/Pengembalian");

    app.get("/syarat")
        .header("host", "arkadia.ranavault.test")
        .await
        .assert_not_found();
    app.get("/privasi")
        .header("host", "arkadia.ranavault.test")
        .await
        .assert_not_found();
    app.get("/pengembalian")
        .header("host", "arkadia.ranavault.test")
        .await
        .assert_not_found();

    Ok(())
}
