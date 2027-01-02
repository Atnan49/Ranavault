use app::actions::categories::{CategoryError, CreateCategoryInput, create_category};
use app::actions::midtrans::signature;
use app::actions::orders::sinkronkan_tertunda;
use app::config::Midtrans;
use app::models::{Category, Event, Order, Organization, OrganizationMember, User};
use laravel::db;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::date;

const HOST: &str = "ranavault.test";
const KEY: &str = "server-key-uji";
const SNAP: &str = "app.sandbox.midtrans.com/snap/v1/transactions";

struct Setup {
    owner: User,
    event: Event,
}

/// A publishable draft owned by a verified organizer, with one category.
async fn setup(slug: &str, jenis: &str, kuota: i32) -> laravel::Result<Setup> {
    let owner = create!(User::factory() {
        email: format!("{slug}@kampus.test"),
        email_verified_at: Some(laravel::now()),
    })
    .await?;
    let org = create!(Organization {
        nama: format!("Org {slug}"),
        slug,
    })
    .await?;
    create!(OrganizationMember {
        organization_id: org.id,
        user_id: owner.id,
        peran: "pemilik",
    })
    .await?;
    let event = create!(Event {
        organization_id: org.id,
        subdomain: slug,
        judul: "Arkadia Fest",
        status: "draf",
        subdomain_terpilih: true,
        tanggal_mulai: Some(date(2027, 3, 1)),
        tanggal_selesai: Some(date(2027, 3, 3)),
    })
    .await?;
    create!(Category {
        event_id: event.id,
        nama: "Utama",
        slug: Some("utama".to_owned()),
        jenis,
        harga: 0,
        kuota,
    })
    .await?;
    Ok(Setup { owner, event })
}

fn notif(order: &Order, status: &str, code: &str) -> serde_json::Value {
    let gross = format!("{}.00", order.jumlah);
    json!({
        "order_id": order.kode,
        "status_code": code,
        "gross_amount": gross,
        "transaction_status": status,
        "fraud_status": "accept",
        "transaction_id": "trx-1",
        "payment_type": "qris",
        "signature_key": signature(&order.kode, code, &gross, KEY),
        "field_baru_dari_midtrans": { "abaikan": true },
    })
}

async fn buy(app: &Application, setup: &Setup, paket: &str) -> laravel::Result<Order> {
    let http = client::fake().with(
        SNAP,
        json!({ "token": "t", "redirect_url": "https://app.sandbox.midtrans.com/snap/v4/redirection/t" }),
    );
    app.post(&format!("/dashboard/event/{}/paket", setup.event.id))
        .acting_as(&setup.owner)
        .header("host", HOST)
        .json(json!({ "paket": paket }))
        .await
        .assert_ok()
        .assert_see("snap/v4/redirection/t");
    http.assert_sent(|request| {
        request.has_header("authorization", "Basic c2VydmVyLWtleS11amk6")
            && request.data()["transaction_details"]["gross_amount"].is_i64()
    });
    latest_order(app).await
}

async fn latest_order(app: &Application) -> laravel::Result<Order> {
    app.scope(async || {
        Ok(Order::query()
            .order_by(Order::id.desc())
            .first()
            .await?
            .expect("an order exists"))
    })
    .await
}

async fn event_state(app: &Application, id: u64) -> laravel::Result<(String, String)> {
    app.scope(async || {
        let event = Event::find(id).await?.expect("event exists");
        Ok((event.status, event.paket))
    })
    .await
}

async fn notify(app: &Application, body: serde_json::Value, expected: u16) {
    app.post("/api/midtrans/notifikasi")
        .header("host", HOST)
        .json(body)
        .await
        .assert_status(expected);
}

#[laravel::test]
async fn free_event_publishes_but_team_or_large_event_needs_a_package(app: Application) -> laravel::Result<()> {
    for (slug, jenis, kuota, expected) in [
        ("gratis-pas", "perorangan", 200, "terbit"),
        ("gratis-lebih", "perorangan", 201, "draf"),
        ("lomba-tim", "tim", 10, "draf"),
    ] {
        let s = app.scope(async || setup(slug, jenis, kuota).await).await?;
        let url = format!("/dashboard/event/{}/terbitkan", s.event.id);
        let response = app
            .post(&url)
            .acting_as(&s.owner)
            .header("host", HOST)
            .json(json!({}))
            .await;
        if expected == "draf" {
            response.assert_status(402);
        }
        assert_eq!(
            event_state(&app, s.event.id).await?,
            (expected.to_owned(), "gratis".to_owned())
        );
    }
    Ok(())
}

#[laravel::test]
async fn paid_order_publishes_the_draft_once(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("bayar-tim", "tim", 10).await).await?;
    let order = buy(&app, &s, "per_event").await?;
    assert_eq!((order.jumlah, order.status.as_str()), (99_000, "menunggu"));
    assert!(!order.is_production);

    let mut palsu = notif(&order, "settlement", "200");
    palsu["signature_key"] = json!("00");
    notify(&app, palsu, 403).await;

    let mut kurang = notif(&order, "settlement", "200");
    kurang["gross_amount"] = json!("1.00");
    kurang["signature_key"] = json!(signature(&order.kode, "200", "1.00", KEY));
    notify(&app, kurang, 400).await;

    notify(&app, json!({ "order_id": order.kode }), 400).await;
    notify(&app, notif(&order, "pending", "201"), 200).await;
    assert_eq!(event_state(&app, s.event.id).await?.0, "draf");

    for _ in 0..2 {
        notify(&app, notif(&order, "settlement", "200"), 200).await;
    }
    notify(&app, notif(&order, "pending", "201"), 200).await;
    notify(&app, notif(&order, "expire", "202"), 200).await;

    let order = latest_order(&app).await?;
    assert_eq!(order.status, "lunas");
    assert_eq!(order.metode_bayar.as_deref(), Some("qris"));
    assert!(order.berlaku_sampai.is_none());
    assert_eq!(
        event_state(&app, s.event.id).await?,
        ("terbit".to_owned(), "per_event".to_owned())
    );
    app.scope(async || {
        let row =
            db::query!("SELECT COUNT(*) AS cnt FROM activity_logs WHERE aksi IN ('order.lunas', 'event.published')")
                .select_one()
                .await?
                .expect("count row");
        assert_eq!(row.try_get::<i64>("cnt")?, 2);
        Ok::<_, laravel::Error>(())
    })
    .await?;

    notify(&app, notif(&order, "refund", "200"), 200).await;
    assert_eq!(latest_order(&app).await?.status, "dikembalikan");
    notify(&app, notif(&order, "settlement", "200"), 200).await;
    assert_eq!(latest_order(&app).await?.status, "dikembalikan");
    Ok(())
}

#[laravel::test]
async fn late_or_suspicious_payments_are_handled(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("telat", "tim", 10).await).await?;
    let order = buy(&app, &s, "per_event").await?;

    let mut challenge = notif(&order, "capture", "201");
    challenge["fraud_status"] = json!("challenge");
    notify(&app, challenge, 200).await;
    assert_eq!(latest_order(&app).await?.status, "menunggu");

    notify(&app, notif(&order, "expire", "202"), 200).await;
    assert_eq!(latest_order(&app).await?.status, "kedaluwarsa");
    notify(&app, notif(&order, "settlement", "200"), 200).await;
    assert_eq!(latest_order(&app).await?.status, "lunas");
    assert_eq!(event_state(&app, s.event.id).await?.0, "terbit");
    Ok(())
}

#[laravel::test]
async fn pending_order_is_reused_and_blocks_deletion(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("ulang", "tim", 10).await).await?;
    let first = buy(&app, &s, "per_event").await?;

    let http = client::fake();
    let url = format!("/dashboard/event/{}/paket", s.event.id);
    app.post(&url)
        .acting_as(&s.owner)
        .header("host", HOST)
        .json(json!({ "paket": "per_event" }))
        .await
        .assert_ok();
    http.assert_nothing_sent();
    assert_eq!(latest_order(&app).await?.id, first.id);

    app.delete(&format!("/dashboard/event/{}", s.event.id))
        .acting_as(&s.owner)
        .header("host", HOST)
        .json(json!({}))
        .await
        .assert_status(409);

    notify(&app, notif(&first, "settlement", "200"), 200).await;
    app.post(&url)
        .acting_as(&s.owner)
        .header("host", HOST)
        .json(json!({ "paket": "tahunan" }))
        .await
        .assert_status(409);
    Ok(())
}

#[laravel::test]
async fn failed_snap_request_leaves_no_pending_order(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("snap-gagal", "tim", 10).await).await?;
    let _http = client::fake().with(SNAP, 401);
    app.post(&format!("/dashboard/event/{}/paket", s.event.id))
        .acting_as(&s.owner)
        .header("host", HOST)
        .json(json!({ "paket": "per_event" }))
        .await
        .assert_status(502);
    assert_eq!(latest_order(&app).await?.status, "gagal");
    Ok(())
}

#[laravel::test]
async fn annual_package_covers_the_organization_until_it_ends(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("tahunan", "tim", 10).await).await?;
    let order = buy(&app, &s, "tahunan").await?;
    assert_eq!(order.jumlah, 699_000);
    notify(&app, notif(&order, "settlement", "200"), 200).await;
    assert_eq!(event_state(&app, s.event.id).await?.1, "tahunan");

    let org_id = s.event.organization_id;
    let publish_second = async |subdomain: &str| {
        let event = app
            .scope(async || {
                let event = create!(Event {
                    organization_id: org_id,
                    subdomain,
                    judul: "Event kedua",
                    status: "draf",
                    subdomain_terpilih: true,
                    tanggal_mulai: Some(date(2027, 4, 1)),
                    tanggal_selesai: Some(date(2027, 4, 2)),
                })
                .await?;
                create!(Category {
                    event_id: event.id,
                    nama: "Tim",
                    slug: Some("tim".to_owned()),
                    jenis: "tim",
                    harga: 0,
                    kuota: 5,
                })
                .await?;
                Ok::<_, laravel::Error>(event)
            })
            .await?;
        app.post(&format!("/dashboard/event/{}/terbitkan", event.id))
            .acting_as(&s.owner)
            .header("host", HOST)
            .json(json!({}))
            .await;
        Ok::<_, laravel::Error>(event_state(&app, event.id).await?.0)
    };
    assert_eq!(publish_second("tahunan-dua").await?, "terbit");

    app.scope(async || {
        let lewat = laravel::now() - 1.hours();
        db::query!("UPDATE orders SET berlaku_sampai = {lewat}").update().await
    })
    .await?;
    assert_eq!(publish_second("tahunan-tiga").await?, "draf");
    Ok(())
}

#[laravel::test]
async fn published_free_event_cannot_grow_past_the_free_package(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("tumbuh", "perorangan", 150).await).await?;
    app.post(&format!("/dashboard/event/{}/terbitkan", s.event.id))
        .acting_as(&s.owner)
        .header("host", HOST)
        .json(json!({}))
        .await;

    let add = async |jenis: &str, kuota: i32| {
        app.scope(async || {
            create_category(
                s.event.organization_id,
                s.event.id,
                s.owner.id,
                CreateCategoryInput {
                    nama: "Baru".to_owned(),
                    slug: None,
                    jenis: jenis.to_owned(),
                    anggota_min: 1,
                    anggota_maks: 3,
                    deskripsi: None,
                    harga: 0,
                    kuota,
                    buka_pada: None,
                    tutup_pada: None,
                    tenggat_karya: None,
                    bobot_penilaian: None,
                },
            )
            .await
        })
        .await
    };
    assert!(matches!(
        add("tim", 1).await,
        Err(CategoryError::Validation("jenis", _))
    ));
    assert!(matches!(
        add("perorangan", 51).await,
        Err(CategoryError::Validation("kuota", _))
    ));
    assert!(add("perorangan", 50).await.is_ok());

    let order = buy(&app, &s, "per_event").await?;
    notify(&app, notif(&order, "settlement", "200"), 200).await;
    assert_eq!(event_state(&app, s.event.id).await?.1, "per_event");
    assert!(add("tim", 5).await.is_ok());
    Ok(())
}

#[laravel::test]
async fn only_managers_of_the_organization_can_buy(app: Application) -> laravel::Result<()> {
    let (s, lain, verifikator) = app
        .scope(async || {
            let s = setup("milik-a", "tim", 10).await?;
            let lain = setup("milik-b", "tim", 10).await?;
            let verifikator = create!(User::factory() {
                email: "verifikator@kampus.test",
                email_verified_at: Some(laravel::now()),
            })
            .await?;
            create!(OrganizationMember {
                organization_id: s.event.organization_id,
                user_id: verifikator.id,
                peran: "verifikator",
            })
            .await?;
            Ok::<_, laravel::Error>((s, lain, verifikator))
        })
        .await?;
    let http = client::fake();
    let url = format!("/dashboard/event/{}/paket", s.event.id);
    for (user, expected) in [(&lain.owner, 404), (&verifikator, 403)] {
        app.post(&url)
            .acting_as(user)
            .header("host", HOST)
            .json(json!({ "paket": "per_event" }))
            .await
            .assert_status(expected);
    }
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test]
async fn missed_notification_is_recovered_from_the_status_api(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("tertunda", "tim", 10).await).await?;
    let order = buy(&app, &s, "per_event").await?;

    app.scope(async || {
        let lama = laravel::now() - 1.hours();
        db::query!("UPDATE orders SET updated_at = {lama}").update().await?;
        let _http = client::fake().with(
            "api.sandbox.midtrans.com/v2/*",
            json!({ "status_code": "404", "status_message": "Transaction doesn't exist." }),
        );
        sinkronkan_tertunda().await
    })
    .await?;
    assert_eq!(latest_order(&app).await?.status, "menunggu");

    let _http = client::fake().with("api.sandbox.midtrans.com/v2/*", notif(&order, "settlement", "200"));
    app.get(&format!(
        "/dashboard/event/{}/paket?order_id={}&status_code=200&transaction_status=settlement",
        s.event.id, order.kode
    ))
    .acting_as(&s.owner)
    .header("host", HOST)
    .await
    .assert_ok();
    assert_eq!(latest_order(&app).await?.status, "lunas");
    assert_eq!(event_state(&app, s.event.id).await?.0, "terbit");
    Ok(())
}

#[laravel::test]
async fn sandbox_payment_never_unlocks_production(app: Application) -> laravel::Result<()> {
    let s = app.scope(async || setup("beda-mode", "tim", 10).await).await?;
    let order = buy(&app, &s, "per_event").await?;
    app.scope(async || {
        db::query!("UPDATE orders SET is_production = TRUE, status = 'lunas'")
            .update()
            .await
    })
    .await?;

    app.post(&format!("/dashboard/event/{}/terbitkan", s.event.id))
        .acting_as(&s.owner)
        .header("host", HOST)
        .json(json!({}))
        .await
        .assert_status(402);
    notify(&app, notif(&order, "refund", "200"), 200).await;
    assert_eq!(latest_order(&app).await?.status, "lunas");
    Ok(())
}

#[test]
fn switching_to_production_is_configuration_only() {
    let sandbox = Midtrans {
        server_key: Some("SB-Mid-server-x".to_owned()),
        is_production: false,
    };
    assert!(sandbox.snap_url().contains("//app.sandbox.midtrans.com/"));
    assert!(sandbox.server_key().is_some());

    let salah = Midtrans {
        is_production: true,
        ..sandbox
    };
    assert!(salah.snap_url().contains("//app.midtrans.com/"));
    assert_eq!(salah.api_url(), "https://api.midtrans.com");
    assert_eq!(salah.server_key(), None);
}
