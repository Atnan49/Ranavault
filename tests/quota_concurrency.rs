use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use app::models::{Category, Event, Registration};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use tokio::sync::Barrier;

fn unique_slug(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{prefix}{nanos}")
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

#[laravel::test]
async fn duplicate_idempotency_key_returns_original_without_double_charge(
    app: Application,
) -> laravel::Result<()> {
    let event = create!(Event {
        subdomain: "idemtest",
        judul: "Idempotency Fest",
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

    let first = app
        .post(&format!("/daftar/{}", category.id))
        .header("host", "idemtest.ranavault.test")
        .json(json!({
            "idempotency_key": "idem-key-001",
            "nama": "Raka Pratama",
            "email": "raka@kampus.test"
        }))
        .await;
    first.assert_created();
    let first_body: Value = serde_json::from_str(&first.text()).unwrap();
    let first_id = first_body["registration"]["id"].as_u64().unwrap();

    let second = app
        .post(&format!("/daftar/{}", category.id))
        .header("host", "idemtest.ranavault.test")
        .json(json!({
            "idempotency_key": "idem-key-001",
            "nama": "Raka Pratama",
            "email": "raka@kampus.test"
        }))
        .await;
    second.assert_ok();
    let second_body: Value = serde_json::from_str(&second.text()).unwrap();
    let second_id = second_body["registration"]["id"].as_u64().unwrap();

    assert_eq!(first_id, second_id);

    let reloaded = Category::find_or_fail(category.id).await?;
    assert_eq!(reloaded.terisi, 1);

    let count = Registration::query()
        .filter(Registration::category_id.eq(category.id))
        .count()
        .await?;
    assert_eq!(count, 1);

    Ok(())
}

#[laravel::test]
async fn cross_event_category_is_rejected_with_404(app: Application) -> laravel::Result<()> {
    create!(Event {
        subdomain: "eventa",
        judul: "Event A",
        status: "terbit",
    })
    .await?;

    let event_b = create!(Event {
        subdomain: "eventb",
        judul: "Event B",
        status: "terbit",
    })
    .await?;

    let cat_b = create!(Category {
        event_id: event_b.id,
        nama: "CTF",
        harga: 75_000,
        kuota: 10,
    })
    .await?;

    app.post(&format!("/daftar/{}", cat_b.id))
        .header("host", "eventa.ranavault.test")
        .json(json!({
            "idempotency_key": "cross-001",
            "nama": "Penyusup",
            "email": "x@kampus.test"
        }))
        .await
        .assert_not_found();

    let reloaded = Category::find_or_fail(cat_b.id).await?;
    assert_eq!(reloaded.terisi, 0);

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn parallel_duplicate_idempotency_key_charges_once() -> laravel::Result<()> {
    let app = Arc::new(non_tx_app());
    let slug = unique_slug("idemp");

    let (event_id, category_id) = app
        .scope(async || {
            let event = create!(Event {
                subdomain: &slug,
                judul: "Parallel Idempotency",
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

            Ok::<(u64, u64), laravel::Error>((event.id, category.id))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(10));
    let host = format!("{slug}.ranavault.test");
    let path = format!("/daftar/{category_id}");

    let mut handles = Vec::with_capacity(10);
    for _ in 0..10 {
        let app = Arc::clone(&app);
        let barrier = Arc::clone(&barrier);
        let host = host.clone();
        let path = path.clone();

        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            let res = app
                .post(&path)
                .header("host", &host)
                .json(json!({
                    "idempotency_key": "same-parallel-key",
                    "nama": "Nadia",
                    "email": "nadia@kampus.test"
                }))
                .await;
            let code = res.status().as_u16();
            let body: Value = serde_json::from_str(&res.text()).unwrap();
            (code, body["registration"]["id"].as_u64().unwrap())
        }));
    }

    let mut ids = Vec::new();
    let mut created_count = 0usize;
    for handle in handles {
        let (code, reg_id) = handle.await.expect("task join");
        assert!(code == 200 || code == 201, "unexpected status {code}");
        if code == 201 {
            created_count += 1;
        }
        ids.push(reg_id);
    }

    let (terisi, reg_count) = app
        .scope(async || {
            let cat = Category::find_or_fail(category_id).await?;
            let count = Registration::query()
                .filter(Registration::category_id.eq(category_id))
                .count()
                .await?;
            db::query!("DELETE FROM events WHERE id = {event_id}")
                .delete()
                .await?;
            Ok::<(i32, u64), laravel::Error>((cat.terisi, count))
        })
        .await?;

    assert_eq!(created_count, 1);
    assert!(ids.iter().all(|id| *id == ids[0]));
    assert_eq!(terisi, 1);
    assert_eq!(reg_count, 1);

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn hundred_concurrent_registrations_allow_exactly_ten_seats() -> laravel::Result<()> {
    let app = Arc::new(non_tx_app());
    let slug = unique_slug("stress");

    let (event_id, category_id) = app
        .scope(async || {
            let event = create!(Event {
                subdomain: &slug,
                judul: "Stress Test 100x",
                status: "terbit",
            })
            .await?;

            let category = create!(Category {
                event_id: event.id,
                nama: "Lomba Utama",
                harga: 85_000,
                kuota: 10,
            })
            .await?;

            Ok::<(u64, u64), laravel::Error>((event.id, category.id))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(100));
    let host = format!("{slug}.ranavault.test");
    let path = format!("/daftar/{category_id}");

    let mut handles = Vec::with_capacity(100);
    for i in 0..100 {
        let app = Arc::clone(&app);
        let barrier = Arc::clone(&barrier);
        let host = host.clone();
        let path = path.clone();

        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            let res = app
                .post(&path)
                .header("host", &host)
                .json(json!({
                    "idempotency_key": format!("stress-key-{i}"),
                    "nama": format!("Peserta {i}"),
                    "email": format!("p{i}@kampus.test")
                }))
                .await;
            res.status().as_u16()
        }));
    }

    let mut created = 0usize;
    let mut conflict = 0usize;
    let mut other = Vec::new();
    for handle in handles {
        match handle.await.expect("task join") {
            201 => created += 1,
            409 => conflict += 1,
            code => other.push(code),
        }
    }

    let (terisi, reg_count) = app
        .scope(async || {
            let cat = Category::find_or_fail(category_id).await?;
            let count = Registration::query()
                .filter(Registration::category_id.eq(category_id))
                .count()
                .await?;
            db::query!("DELETE FROM events WHERE id = {event_id}")
                .delete()
                .await?;
            Ok::<(i32, u64), laravel::Error>((cat.terisi, count))
        })
        .await?;

    assert!(other.is_empty(), "unexpected HTTP codes: {other:?}");
    assert_eq!(created, 10, "expected exactly 10 created, got {created}");
    assert_eq!(conflict, 90, "expected exactly 90 conflicts, got {conflict}");
    assert_eq!(terisi, 10);
    assert_eq!(reg_count, 10);

    Ok(())
}

#[laravel::test]
async fn invalid_email_is_rejected_with_422(app: Application) -> laravel::Result<()> {
    let event = create!(Event {
        subdomain: "valtest",
        judul: "Validation Fest",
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

    app.post(&format!("/daftar/{}", category.id))
        .header("host", "valtest.ranavault.test")
        .json(json!({
            "idempotency_key": "val-001",
            "nama": "Budi",
            "email": "bukan-email-valid"
        }))
        .await
        .assert_status(422);

    assert_eq!(Category::find_or_fail(category.id).await?.terisi, 0);

    Ok(())
}

#[laravel::test]
async fn duplicate_idempotency_key_different_category_returns_409(
    app: Application,
) -> laravel::Result<()> {
    let event = create!(Event {
        subdomain: "idemcat",
        judul: "Idem Cat Fest",
        status: "terbit",
    })
    .await?;

    let cat_a = create!(Category {
        event_id: event.id,
        nama: "Web App",
        harga: 85_000,
        kuota: 10,
    })
    .await?;
    let cat_b = create!(Category {
        event_id: event.id,
        nama: "CTF",
        harga: 75_000,
        kuota: 10,
    })
    .await?;

    app.post(&format!("/daftar/{}", cat_a.id))
        .header("host", "idemcat.ranavault.test")
        .json(json!({
            "idempotency_key": "cross-cat-key",
            "nama": "Sari",
            "email": "sari@kampus.test"
        }))
        .await
        .assert_created();

    app.post(&format!("/daftar/{}", cat_b.id))
        .header("host", "idemcat.ranavault.test")
        .json(json!({
            "idempotency_key": "cross-cat-key",
            "nama": "Sari",
            "email": "sari@kampus.test"
        }))
        .await
        .assert_status(409);

    assert_eq!(Category::find_or_fail(cat_a.id).await?.terisi, 1);
    assert_eq!(Category::find_or_fail(cat_b.id).await?.terisi, 0);

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn parallel_duplicate_idempotency_key_on_last_seat_returns_original() -> laravel::Result<()> {
    let app = Arc::new(non_tx_app());
    let slug = unique_slug("lastseat");

    let (event_id, category_id) = app
        .scope(async || {
            let event = create!(Event {
                subdomain: &slug,
                judul: "Last Seat Test",
                status: "terbit",
            })
            .await?;

            let category = create!(Category {
                event_id: event.id,
                nama: "VIP",
                harga: 100_000,
                kuota: 1,
            })
            .await?;

            Ok::<(u64, u64), laravel::Error>((event.id, category.id))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(10));
    let host = format!("{slug}.ranavault.test");
    let path = format!("/daftar/{category_id}");

    let mut handles = Vec::with_capacity(10);
    for _ in 0..10 {
        let app = Arc::clone(&app);
        let barrier = Arc::clone(&barrier);
        let host = host.clone();
        let path = path.clone();

        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            let res = app
                .post(&path)
                .header("host", &host)
                .json(json!({
                    "idempotency_key": "last-seat-same-key",
                    "nama": "Rina",
                    "email": "rina@kampus.test"
                }))
                .await;
            let code = res.status().as_u16();
            let text = res.text();
            (code, text)
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        results.push(handle.await.expect("task join"));
    }

    let (terisi, reg_count) = app
        .scope(async || {
            let cat = Category::find_or_fail(category_id).await?;
            let count = Registration::query()
                .filter(Registration::category_id.eq(category_id))
                .count()
                .await?;
            db::query!("DELETE FROM events WHERE id = {event_id}")
                .delete()
                .await?;
            Ok::<(i32, u64), laravel::Error>((cat.terisi, count))
        })
        .await?;

    let mut ids = Vec::new();
    let mut created_count = 0usize;
    for (code, text) in results {
        assert!(code == 200 || code == 201, "expected 200/201 on last-seat replay, got {code}: {text}");
        if code == 201 {
            created_count += 1;
        }
        let body: Value = serde_json::from_str(&text).unwrap();
        ids.push(body["registration"]["id"].as_u64().unwrap());
    }

    assert_eq!(created_count, 1);
    assert!(ids.iter().all(|id| *id == ids[0]));
    assert_eq!(terisi, 1);
    assert_eq!(reg_count, 1);

    Ok(())
}
