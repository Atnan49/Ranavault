use app::actions::expirations::release_expired_registrations;
use app::actions::registrations::{ReserveSeatInput, reserve_seat};
use app::jobs::SendRegistrationConfirmation;
use app::models::{Category, Event, Payment, Registration};
use laravel::db;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

fn db_queue_app() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

fn strip_portal_origin<'a>(url: &'a str, subdomain: &str) -> &'a str {
    let with_port = format!("http://{subdomain}.ranavault.test:8000");
    let plain = format!("http://{subdomain}.ranavault.test");
    url.strip_prefix(&with_port)
        .or_else(|| url.strip_prefix(&plain))
        .unwrap_or(url)
}

async fn register_and_get_upload_url(
    app: &Application,
    subdomain: &str,
    category_id: u64,
    idempotency_key: &str,
    nama: &str,
    email: &str,
) -> (u64, String) {
    let res = app
        .post(&format!("/daftar/{category_id}"))
        .header("host", format!("{subdomain}.ranavault.test"))
        .json(json!({
            "idempotency_key": idempotency_key,
            "nama": nama,
            "email": email,
        }))
        .await;
    res.assert_created();
    let body: Value = serde_json::from_str(&res.text()).unwrap();
    let reg_id = body["registration"]["id"].as_u64().unwrap();
    let upload_url = body["upload_url"].as_str().unwrap().to_owned();
    (reg_id, upload_url)
}

#[laravel::test]
async fn upload_rejects_svg_html_and_oversized_pdf(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let event = create!(Event {
        subdomain: "uploadrej",
        judul: "Upload Reject Fest",
        status: "terbit",
    })
    .await?;
    let category = create!(Category {
        event_id: event.id,
        nama: "UI/UX",
        harga: 75_000,
        kuota: 10,
    })
    .await?;
    let (reg_id, upload_url) = register_and_get_upload_url(
        &app,
        "uploadrej",
        category.id,
        "rej-001",
        "Bima",
        "bima@kampus.test",
    )
    .await;
    let upload_path = strip_portal_origin(&upload_url, "uploadrej");

    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
    app.post(upload_path)
        .header("host", "uploadrej.ranavault.test")
        .header("x-filename", "bukti.svg")
        .body(svg.to_vec())
        .await
        .assert_status(422);

    let html = b"<!DOCTYPE html><html><script>alert(1)</script></html>";
    app.post(upload_path)
        .header("host", "uploadrej.ranavault.test")
        .header("x-filename", "fake.pdf")
        .body(html.to_vec())
        .await
        .assert_status(422);

    let mut oversized = b"%PDF-1.4\n".to_vec();
    oversized.resize(5 * 1024 * 1024 + 10, b'0');
    app.post(upload_path)
        .header("host", "uploadrej.ranavault.test")
        .header("x-filename", "big.pdf")
        .body(oversized)
        .await
        .assert_status(422);

    let payment_count = Payment::query()
        .filter(Payment::registration_id.eq(reg_id))
        .count()
        .await?;
    assert_eq!(payment_count, 0);

    Ok(())
}

#[laravel::test]
async fn valid_pdf_is_served_only_via_valid_signed_url(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let event = create!(Event {
        subdomain: "uploadok",
        judul: "Upload OK Fest",
        status: "terbit",
    })
    .await?;
    let category = create!(Category {
        event_id: event.id,
        nama: "Web App",
        harga: 85_000,
        kuota: 10,
    })
    .await?;
    let (reg_id, upload_url) = register_and_get_upload_url(
        &app,
        "uploadok",
        category.id,
        "ok-001",
        "Raka",
        "raka@kampus.test",
    )
    .await;

    let pdf = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n%%EOF\n";

    // Unsigned proof upload must be rejected (403 Forbidden)
    app.post(&format!("/status/{reg_id}/bukti"))
        .header("host", "uploadok.ranavault.test")
        .header("x-filename", "bukti.pdf")
        .body(pdf.to_vec())
        .await
        .assert_forbidden();

    let upload_path = strip_portal_origin(&upload_url, "uploadok");
    let upload = app
        .post(upload_path)
        .header("host", "uploadok.ranavault.test")
        .header("x-filename", "bukti.pdf")
        .body(pdf.to_vec())
        .await;
    upload.assert_ok();

    let body: Value = serde_json::from_str(&upload.text()).unwrap();
    let payment_id = body["payment_id"].as_u64().unwrap();
    let signed_url = body["signed_url"].as_str().unwrap();

    let reg = Registration::find_or_fail(reg_id).await?;
    assert!(reg.bukti_diunggah_pada.is_some());

    // Without signature -> 403
    app.get(&format!("/berkas-privat/{payment_id}"))
        .header("host", "uploadok.ranavault.test")
        .await
        .assert_forbidden();

    // Tampered signature -> 403
    let tampered = format!("{signed_url}x");
    let tampered_path = strip_portal_origin(&tampered, "uploadok");
    app.get(tampered_path)
        .header("host", "uploadok.ranavault.test")
        .await
        .assert_forbidden();

    // Valid signed URL -> 200 PDF + nosniff
    let valid_path = strip_portal_origin(signed_url, "uploadok");
    let ok = app
        .get(valid_path)
        .header("host", "uploadok.ranavault.test")
        .await;
    ok.assert_ok();
    assert_eq!(
        ok.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("application/pdf")
    );
    assert_eq!(
        ok.headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    // Expired signed URL -> 403
    app.travel(20.minutes());
    app.get(valid_path)
        .header("host", "uploadok.ranavault.test")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = db_queue_app)]
async fn confirmation_email_job_enqueues_once_on_database_and_runs(
    app: Application,
) -> laravel::Result<()> {
    let event = create!(Event {
        subdomain: "mailtest",
        judul: "Mail Queue Fest",
        status: "terbit",
    })
    .await?;
    let category = create!(Category {
        event_id: event.id,
        nama: "CTF",
        harga: 75_000,
        kuota: 10,
    })
    .await?;

    let reserved = reserve_seat(ReserveSeatInput {
        event_id: event.id,
        category_id: category.id,
        idempotency_key: "mail-001".to_owned(),
        nama: "Nadia".to_owned(),
        email: "nadia@kampus.test".to_owned(),
        ttl_minutes: 60,
    })
    .await
    .unwrap();

    // Idempotent replay must NOT enqueue a second email job
    let replay = reserve_seat(ReserveSeatInput {
        event_id: event.id,
        category_id: category.id,
        idempotency_key: "mail-001".to_owned(),
        nama: "Nadia".to_owned(),
        email: "nadia@kampus.test".to_owned(),
        ttl_minutes: 60,
    })
    .await
    .unwrap();
    assert!(!replay.created);

    let job_row = db::query!("SELECT COUNT(*) AS cnt FROM jobs")
        .select_one()
        .await?
        .expect("count row");
    let job_count: i64 = job_row.try_get("cnt")?;
    assert_eq!(job_count, 1);

    app.job(SendRegistrationConfirmation {
        registration_id: reserved.registration.id,
    })
    .await
    .assert_succeeded();

    Ok(())
}

#[laravel::test]
async fn scheduler_releases_only_expired_without_proof_exactly_once(
    _app: Application,
) -> laravel::Result<()> {
    let event = create!(Event {
        subdomain: "exptest",
        judul: "Expiry Fest",
        status: "terbit",
    })
    .await?;
    let category = create!(Category {
        event_id: event.id,
        nama: "Seminar",
        harga: 50_000,
        kuota: 10,
    })
    .await?;

    let now = laravel::now();
    let reg_a = reserve_seat(ReserveSeatInput {
        event_id: event.id,
        category_id: category.id,
        idempotency_key: "exp-a".to_owned(),
        nama: "Expired No Proof".to_owned(),
        email: "a@kampus.test".to_owned(),
        ttl_minutes: 10,
    })
    .await
    .unwrap()
    .registration;
    let mut reg_b = reserve_seat(ReserveSeatInput {
        event_id: event.id,
        category_id: category.id,
        idempotency_key: "exp-b".to_owned(),
        nama: "Expired With Proof".to_owned(),
        email: "b@kampus.test".to_owned(),
        ttl_minutes: 10,
    })
    .await
    .unwrap()
    .registration;
    let reg_c = reserve_seat(ReserveSeatInput {
        event_id: event.id,
        category_id: category.id,
        idempotency_key: "exp-c".to_owned(),
        nama: "Still Active".to_owned(),
        email: "c@kampus.test".to_owned(),
        ttl_minutes: 60,
    })
    .await
    .unwrap()
    .registration;

    let past = now.clone() - 5.minutes();
    let reg_a_id = reg_a.id;
    let reg_b_id = reg_b.id;
    db::query!("UPDATE registrations SET kedaluwarsa_pada = {past} WHERE id IN ({reg_a_id}, {reg_b_id})")
        .update()
        .await?;
    update!(reg_b { bukti_diunggah_pada: Some(now.clone() - 10.minutes()) }).await?;

    let released_first = release_expired_registrations(now.clone().into()).await?;
    let released_second = release_expired_registrations(now.into()).await?;

    assert_eq!(released_first, 1);
    assert_eq!(released_second, 0);

    let reloaded_cat = Category::find_or_fail(category.id).await?;
    assert_eq!(reloaded_cat.terisi, 2);

    let reloaded_a = Registration::find_or_fail(reg_a.id).await?;
    assert_eq!(reloaded_a.status, "kedaluwarsa");
    assert!(reloaded_a.kuota_dilepas_pada.is_some());

    let reloaded_b = Registration::find_or_fail(reg_b.id).await?;
    assert_eq!(reloaded_b.status, "menunggu_bayar");
    assert!(reloaded_b.kuota_dilepas_pada.is_none());

    let reloaded_c = Registration::find_or_fail(reg_c.id).await?;
    assert_eq!(reloaded_c.status, "menunggu_bayar");
    assert!(reloaded_c.kuota_dilepas_pada.is_none());

    Ok(())
}

#[laravel::test]
async fn upload_after_expiry_returns_409_and_creates_no_payment(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let event = create!(Event {
        subdomain: "lateproof",
        judul: "Late Proof Fest",
        status: "terbit",
    })
    .await?;
    let category = create!(Category {
        event_id: event.id,
        nama: "Web App",
        harga: 85_000,
        kuota: 10,
    })
    .await?;
    let (reg_id, upload_url) = register_and_get_upload_url(
        &app,
        "lateproof",
        category.id,
        "late-001",
        "Late",
        "late@kampus.test",
    )
    .await;

    let past = laravel::now() - 5.minutes();
    db::query!("UPDATE registrations SET kedaluwarsa_pada = {past} WHERE id = {reg_id}")
        .update()
        .await?;
    assert_eq!(release_expired_registrations(laravel::now().into()).await?, 1);

    let pdf = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n%%EOF\n";
    let upload_path = strip_portal_origin(&upload_url, "lateproof");
    app.post(upload_path)
        .header("host", "lateproof.ranavault.test")
        .body(pdf.to_vec())
        .await
        .assert_status(409);

    let payment_count = Payment::query()
        .filter(Payment::registration_id.eq(reg_id))
        .count()
        .await?;
    assert_eq!(payment_count, 0);

    Ok(())
}
