use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use laravel::console::{Console, command};
use laravel::db;
use laravel::mail::{self, Message};
use laravel::model::create;
use laravel::storage;
use laravel::task;
use laravel::time::ToSpan;
use laravel::url;
use tokio::sync::Barrier;

use crate::actions::expirations::release_expired_registrations;
use crate::actions::registrations::{ReserveError, ReserveSeatInput, reserve_seat};
use crate::config::Domains;
use crate::http::handlers::portal;
use crate::models::{Category, Event, Organization, Registration};

/// Seed two temporary demo events for Task 6 dual-subdomain verification.
#[command("tahap1:seed")]
pub async fn seed(console: &mut Console) -> laravel::Result<()> {
    let demo_org = match Organization::first_where(Organization::slug.eq("tahap1-demo")).await? {
        Some(org) => org,
        None => {
            create!(Organization {
                nama: "Ranavault Demo Tahap 1",
                slug: "tahap1-demo",
            })
            .await?
        }
    };

    let arkadia = match Event::first_where(Event::subdomain.eq("arkadia")).await? {
        Some(event) => event,
        None => {
            create!(Event {
                organization_id: demo_org.id,
                subdomain: "arkadia",
                judul: "Arkadia Fest 2027",
                status: "terbit",
            })
            .await?
        }
    };

    let category = match Category::first_where(Category::event_id.eq(arkadia.id)).await? {
        Some(cat) => cat,
        None => {
            create!(Category {
                event_id: arkadia.id,
                nama: "Lomba Utama",
                harga: 85_000,
                kuota: 10,
            })
            .await?
        }
    };

    if Event::first_where(Event::subdomain.eq("forumproduk"))
        .await?
        .is_none()
    {
        create!(Event {
            organization_id: demo_org.id,
            subdomain: "forumproduk",
            judul: "Forum Produk Nusantara",
            status: "terbit",
        })
        .await?;
    }

    let portal_base = laravel::config().section::<Domains>().portal_base_domain();
    console.line(format!("arkadia: https://arkadia.{portal_base} (category_id={})", category.id));
    console.line(format!("forumproduk: https://forumproduk.{portal_base}"));

    Ok(())
}

/// Run self-cleaning Task 6 verification (100 concurrent quota, expiry, storage, signed URL).
#[command("tahap1:verify-cloud")]
pub async fn verify_cloud(console: &mut Console) -> laravel::Result<()> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let slug = format!("stresscloud{ms}");
    let storage_path = format!("proofs/tahap1-verify-{ms}.pdf");

    let temp_org = create!(Organization {
        nama: "Cloud Verify Org",
        slug: &format!("verify-{slug}"),
    })
    .await?;
    let temp_org_id = temp_org.id;

    let event = create!(Event {
        organization_id: temp_org_id,
        subdomain: &slug,
        judul: "Cloud Verify 100x",
        status: "terbit",
    })
    .await?;
    let event_id = event.id;

    let category = create!(Category {
        event_id,
        nama: "Uji Kuota Cloud",
        harga: 85_000,
        kuota: 10,
    })
    .await?;
    let category_id = category.id;

    let mut created_ids = Vec::with_capacity(10);
    let outcome = run_cloud_checks(
        ms,
        &slug,
        event_id,
        category_id,
        &storage_path,
        &mut created_ids,
    )
    .await;

    let _ = storage::delete(&storage_path).await;
    for reg_id in &created_ids {
        let pattern = format!("%\"registration_id\":{reg_id}%");
        let _ = db::query!("DELETE FROM jobs WHERE payload LIKE {pattern}")
            .delete()
            .await;
    }
    let _ = db::query!("DELETE FROM events WHERE id = {event_id}")
        .delete()
        .await;
    let _ = db::query!("DELETE FROM organizations WHERE id = {temp_org_id}")
        .delete()
        .await;

    let summary = outcome?;
    console.line(summary);
    Ok(())
}

async fn run_cloud_checks(
    ms: u128,
    slug: &str,
    event_id: u64,
    category_id: u64,
    storage_path: &str,
    created_ids: &mut Vec<u64>,
) -> laravel::Result<String> {
    let barrier = Arc::new(Barrier::new(100));
    let mut handles = Vec::with_capacity(100);

    for i in 0..100 {
        let barrier = Arc::clone(&barrier);
        let key = format!("cloud-stress-{ms}-{i}");
        let nama = format!("Peserta Cloud {i}");
        let email = format!("cloud{i}@ranavault.test");

        handles.push(task::spawn(async move {
            barrier.wait().await;
            reserve_seat(ReserveSeatInput {
                event_id,
                category_id,
                idempotency_key: key,
                nama,
                email,
                ttl_minutes: 60,
            })
            .await
        }));
    }

    let mut created = 0usize;
    let mut quota_full = 0usize;
    let mut other = Vec::new();

    for handle in handles {
        match handle
            .await
            .map_err(|err| laravel::Error::msg(format!("task join failed: {err}")))?
        {
            Ok(res) if res.created => {
                created += 1;
                created_ids.push(res.registration.id);
            }
            Ok(_) => other.push("unexpected replay".to_owned()),
            Err(ReserveError::QuotaFull) => quota_full += 1,
            Err(err) => other.push(format!("{err:?}")),
        }
    }

    let cat = Category::find_or_fail(category_id).await?;
    let reg_count = Registration::query()
        .filter(Registration::category_id.eq(category_id))
        .count()
        .await?;

    if !other.is_empty() || created != 10 || quota_full != 90 || cat.terisi != 10 || reg_count != 10 {
        return Err(laravel::Error::msg(format!(
            "concurrency check failed: created={created}, quota_full={quota_full}, terisi={}, reg_count={reg_count}, other={other:?}",
            cat.terisi
        )));
    }

    let now = laravel::now();
    let past = now.clone() - 5.minutes();
    let first_reg_id = created_ids[0];
    db::query!("UPDATE registrations SET kedaluwarsa_pada = {past} WHERE id = {first_reg_id}")
        .update()
        .await?;

    let released_first = release_expired_registrations(now.clone().into()).await?;
    let released_second = release_expired_registrations(now.into()).await?;
    let cat_after_expiry = Category::find_or_fail(category_id).await?;

    if released_first != 1 || released_second != 0 || cat_after_expiry.terisi != 9 {
        return Err(laravel::Error::msg(format!(
            "expiry check failed: released_first={released_first}, released_second={released_second}, terisi_after={}",
            cat_after_expiry.terisi
        )));
    }

    let sample = b"%PDF-1.4\n%%EOF\n";
    storage::put(storage_path, sample.as_slice()).await?;
    let read_back = storage::get(storage_path).await?;
    if read_back.as_ref() != sample {
        return Err(laravel::Error::msg("storage round-trip bytes mismatch"));
    }

    let signed_url =
        url::temporary_signed_route(portal::proofs::show, 15.minutes(), (slug, 1u64))?;
    if !signed_url.contains("signature=") {
        return Err(laravel::Error::msg("signed URL missing signature parameter"));
    }

    Ok(format!(
        "TAHAP 1 CLOUD VERIFY: PASS (created={created}, quota_full={quota_full}, terisi={}, reg_count={reg_count}, expiry={released_first}->{released_second} terisi={}, storage=ok, signed_url=ok, cleanup=done)",
        cat.terisi, cat_after_expiry.terisi
    ))
}

/// Enqueue a test email to verify live queue worker and mail provider (Resend).
#[command("tahap1:test-mail")]
pub async fn test_mail(
    /// Recipient email address.
    email: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let recipient = email.trim();
    let message = Message::new()
        .subject("Uji Email Ranavault (Tahap 1)")
        .text("Halo! Email uji Ranavault lewat antrean database dan Resend dari Laravel Cloud Singapore berhasil terkirim.");

    mail::to(recipient).queue(message).await?;
    console.line(format!("Queued test email to {recipient}. Run `queue:work` to deliver."));
    Ok(())
}

/// Remove the temporary demo events seeded by `tahap1:seed`.
#[command("tahap1:cleanup")]
pub async fn cleanup(console: &mut Console) -> laravel::Result<()> {
    let deleted = db::query!("DELETE FROM events WHERE subdomain IN ('arkadia', 'forumproduk')")
        .delete()
        .await?;
    let _ = db::query!("DELETE FROM organizations WHERE slug = 'tahap1-demo'")
        .delete()
        .await;
    console.line(format!("Deleted {deleted} temporary demo event(s)."));
    Ok(())
}
