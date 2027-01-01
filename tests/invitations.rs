use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use app::actions::invitations::{create_invitation, hash_invitation_token};
use app::models::{
    ActivityLog, OrgRole, Organization, OrganizationInvitation, OrganizationMember, User,
};
use laravel::db;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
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

async fn setup_owner(email: &str, verified: bool) -> laravel::Result<(User, Organization)> {
    let user = if verified {
        create!(User::factory() { name: "Pemilik", email }).await?
    } else {
        let email_owned = email.to_owned();
        User::factory()
            .unverified()
            .state(move |u, _| u.name("Pemilik").email(email_owned.clone()))
            .create()
            .await?
    };
    let org = create!(Organization {
        nama: "Komunitas Teknologi",
        slug: &unique_tag("komtek"),
        info_pembayaran: Some("BCA 1234567890 RAHASIA"),
    })
    .await?;
    create!(OrganizationMember {
        organization_id: org.id,
        user_id: user.id,
        peran: "pemilik",
    })
    .await?;
    Ok((user, org))
}

#[laravel::test]
async fn invite_stores_only_sha256_hash_and_queues_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let (owner, org) = setup_owner("inv-owner@kampus.test", true).await?;

    let res = app
        .post("/dashboard/organisasi/undangan")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .json(json!({
            "email": "panitia@kampus.test",
            "peran": "verifikator"
        }))
        .await;
    res.assert_redirect();

    let inv = OrganizationInvitation::first_where(
        OrganizationInvitation::organization_id.eq(org.id)
            & OrganizationInvitation::email.eq("panitia@kampus.test"),
    )
    .await?
    .expect("invitation stored");
    assert_eq!(inv.peran, "verifikator");
    assert_eq!(inv.token_hash.len(), 64);

    let log = ActivityLog::first_where(
        ActivityLog::organization_id.eq(org.id) & ActivityLog::aksi.eq("member.invited"),
    )
    .await?;
    assert!(log.is_some());

    let queued = mail.queued::<laravel::mail::Message>();
    assert_eq!(queued.len(), 1);
    let body = queued[0].text().unwrap_or_default();
    assert!(!body.contains(&inv.token_hash), "raw URL must not expose DB hash");

    Ok(())
}

#[laravel::test]
async fn unverified_owner_cannot_send_invitation(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let (owner, org) = setup_owner("unv-owner@kampus.test", false).await?;

    let res = app
        .post("/dashboard/organisasi/undangan")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .json(json!({
            "email": "spam@kampus.test",
            "peran": "admin_event"
        }))
        .await;
    assert_eq!(res.status().as_u16(), 403);

    let count = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(org.id))
        .count()
        .await?;
    assert_eq!(count, 0);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn duplicate_invite_cancels_previous_and_rejects_existing_member(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let (owner, org) = setup_owner("dup-owner@kampus.test", true).await?;

    let existing = create!(User::factory() {
        name: "Sudah Anggota",
        email: "sudah@kampus.test",
    })
    .await?;
    create!(OrganizationMember {
        organization_id: org.id,
        user_id: existing.id,
        peran: "admin_event",
    })
    .await?;

    app.post("/dashboard/organisasi/undangan")
        .header("host", "ranavault.test")
        .acting_as(&owner)
        .json(json!({
            "email": "sudah@kampus.test",
            "peran": "verifikator"
        }))
        .await
        .assert_status(422);

    let (first, raw_first) =
        create_invitation(org.id, owner.id, "ulang@kampus.test", OrgRole::Verifikator).await?;
    let (second, raw_second) =
        create_invitation(org.id, owner.id, "ulang@kampus.test", OrgRole::AdminEvent).await?;

    assert_ne!(first.id, second.id);
    assert_ne!(raw_first, raw_second);
    assert_eq!(second.token_hash, hash_invitation_token(&raw_second));

    let reloaded_first = OrganizationInvitation::find_or_fail(first.id).await?;
    assert!(reloaded_first.cancelled_at.is_some());

    let cancelled_log = ActivityLog::first_where(
        ActivityLog::organization_id.eq(org.id)
            & ActivityLog::aksi.eq("member.invitation_cancelled"),
    )
    .await?;
    assert!(cancelled_log.is_some());

    // Old token can no longer be accepted
    let invitee = create!(User::factory() {
        name: "Ulang",
        email: "ulang@kampus.test",
    })
    .await?;
    let old_res = app
        .post(&format!("/undangan/{raw_first}/terima"))
        .header("host", "ranavault.test")
        .acting_as(&invitee)
        .await;
    assert!(
        old_res.status().as_u16() == 410 || old_res.status().as_u16() == 422,
        "expected 410/422 for cancelled invite, got {}",
        old_res.status().as_u16()
    );

    Ok(())
}

#[laravel::test]
async fn guest_can_preview_invitation_without_leaking_internal_data(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org) = setup_owner("prev-owner@kampus.test", true).await?;
    let (_inv, raw_token) =
        create_invitation(org.id, owner.id, "tamu@kampus.test", OrgRole::PetugasCheckIn).await?;

    let preview = app
        .get(&format!("/undangan/{raw_token}"))
        .header("host", "ranavault.test")
        .await;
    preview.assert_ok();
    preview.assert_see("Komunitas Teknologi");
    preview.assert_see("Petugas check-in");
    preview.assert_see("berlaku");
    preview.assert_dont_see("BCA 1234567890 RAHASIA");
    preview.assert_dont_see("prev-owner@kampus.test");

    Ok(())
}

#[laravel::test]
async fn accept_invitation_rejects_mismatched_email_without_consuming(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org) = setup_owner("mis-owner@kampus.test", true).await?;
    let (inv, raw_token) =
        create_invitation(org.id, owner.id, "panitia@kampus.test", OrgRole::AdminEvent).await?;

    let wrong = create!(User::factory() {
        name: "Orang Lain",
        email: "oranglain@kampus.test",
    })
    .await?;

    app.post(&format!("/undangan/{raw_token}/terima"))
        .header("host", "ranavault.test")
        .acting_as(&wrong)
        .await
        .assert_forbidden();

    let reloaded = OrganizationInvitation::find_or_fail(inv.id).await?;
    assert!(reloaded.accepted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn accept_invitation_marks_email_verified_and_sets_active_org(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org) = setup_owner("acc-owner@kampus.test", true).await?;
    let (inv, raw_token) =
        create_invitation(org.id, owner.id, "baru.panitia@kampus.test", OrgRole::Verifikator)
            .await?;

    let invitee = User::factory()
        .unverified()
        .state(|u, _| u.name("Baru Panitia").email("baru.panitia@kampus.test"))
        .create()
        .await?;

    let res = app
        .post(&format!("/undangan/{raw_token}/terima"))
        .header("host", "ranavault.test")
        .acting_as(&invitee)
        .await;
    res.assert_redirect_to("/dashboard");

    assert!(User::find_or_fail(invitee.id).await?.email_verified_at.is_some());
    assert!(OrganizationInvitation::find_or_fail(inv.id).await?.accepted_at.is_some());

    let member = OrganizationMember::first_where(
        OrganizationMember::organization_id.eq(org.id)
            & OrganizationMember::user_id.eq(invitee.id),
    )
    .await?
    .expect("membership created");
    assert_eq!(member.peran, "verifikator");

    Ok(())
}

#[laravel::test]
async fn expired_or_cancelled_invitation_cannot_be_accepted(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org) = setup_owner("exp-owner@kampus.test", true).await?;
    let (inv, raw_token) =
        create_invitation(org.id, owner.id, "telat@kampus.test", OrgRole::Verifikator).await?;

    let past = laravel::now() - 1.hours();
    let inv_id = inv.id as i64;
    db::query!("UPDATE organization_invitations SET expires_at = {past} WHERE id = {inv_id}")
        .update()
        .await?;

    let invitee = create!(User::factory() {
        name: "Telat",
        email: "telat@kampus.test",
    })
    .await?;

    let res = app
        .post(&format!("/undangan/{raw_token}/terima"))
        .header("host", "ranavault.test")
        .acting_as(&invitee)
        .await;
    assert!(res.status().as_u16() == 410 || res.status().as_u16() == 422);

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_accept_invitation_creates_one_member() -> laravel::Result<()> {
    let app = Arc::new(non_tx_app());
    let tag = unique_tag("par-inv");

    let (org_id, owner_id, invitee, raw_token) = app
        .scope(async || {
            let (owner, org) = setup_owner(&format!("{tag}-owner@kampus.test"), true).await?;
            let invitee = create!(User::factory() {
                name: "Paralel",
                email: format!("{tag}-inv@kampus.test"),
            })
            .await?;
            let (_inv, raw) =
                create_invitation(org.id, owner.id, &invitee.email, OrgRole::AdminEvent).await?;
            Ok::<(u64, u64, User, String), laravel::Error>((org.id, owner.id, invitee, raw))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let a = Arc::clone(&app);
        let b = Arc::clone(&barrier);
        let u = invitee.clone();
        let tok = raw_token.clone();
        handles.push(tokio::spawn(async move {
            b.wait().await;
            a.post(&format!("/undangan/{tok}/terima"))
                .header("host", "ranavault.test")
                .acting_as(&u)
                .await
                .status()
                .as_u16()
        }));
    }

    let c1 = handles.remove(0).await.expect("h1");
    let c2 = handles.remove(0).await.expect("h2");

    let (member_count, joined_logs) = app
        .scope(async || {
            let mc = OrganizationMember::query()
                .filter(
                    OrganizationMember::organization_id.eq(org_id)
                        & OrganizationMember::user_id.eq(invitee.id),
                )
                .count()
                .await?;
            let jl = ActivityLog::query()
                .filter(
                    ActivityLog::organization_id.eq(org_id)
                        & ActivityLog::aksi.eq("member.joined"),
                )
                .count()
                .await?;
            let oid = owner_id as i64;
            let iid = invitee.id as i64;
            db::query!("DELETE FROM organizations WHERE id = {org_id}").delete().await?;
            db::query!("DELETE FROM users WHERE id IN ({oid}, {iid})").delete().await?;
            Ok::<(u64, u64), laravel::Error>((mc, jl))
        })
        .await?;

    let mut codes = [c1, c2];
    codes.sort();
    assert!(
        codes[0] == 302 || codes[0] == 303,
        "expected one redirect success, got {codes:?}"
    );
    assert!(
        codes[1] != 500,
        "parallel accept must never return 500, got {codes:?}"
    );
    assert_eq!(member_count, 1);
    assert_eq!(joined_logs, 1);

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_duplicate_create_invitation_never_returns_500() -> laravel::Result<()> {
    let app = Arc::new(non_tx_app());
    let tag = unique_tag("par-create-inv");
    let target_email = format!("{tag}-target@kampus.test");

    let (org_id, owner_id) = app
        .scope(async || {
            let (owner, org) = setup_owner(&format!("{tag}-owner@kampus.test"), true).await?;
            Ok::<(u64, u64), laravel::Error>((org.id, owner.id))
        })
        .await?;

    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let a = Arc::clone(&app);
        let b = Arc::clone(&barrier);
        let email = target_email.clone();
        handles.push(tokio::spawn(async move {
            b.wait().await;
            a.scope(async || {
                create_invitation(org_id, owner_id, &email, OrgRole::Verifikator).await
            })
            .await
        }));
    }

    let r1 = handles.remove(0).await.expect("h1");
    let r2 = handles.remove(0).await.expect("h2");

    let open_count = app
        .scope(async || {
            let count = OrganizationInvitation::query()
                .filter(
                    OrganizationInvitation::organization_id.eq(org_id)
                        & OrganizationInvitation::email.eq(&target_email)
                        & OrganizationInvitation::cancelled_at.is_null(),
                )
                .count()
                .await?;
            let oid = owner_id as i64;
            db::query!("DELETE FROM organizations WHERE id = {org_id}").delete().await?;
            db::query!("DELETE FROM users WHERE id = {oid}").delete().await?;
            Ok::<u64, laravel::Error>(count)
        })
        .await?;

    assert!(r1.is_ok(), "first parallel invite failed: {r1:?}");
    assert!(r2.is_ok(), "second parallel invite failed: {r2:?}");
    assert_eq!(open_count, 1);

    Ok(())
}

#[laravel::test]
async fn inertia_accept_mismatch_returns_redirect_with_status(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org) = setup_owner("in-owner@kampus.test", true).await?;
    let (_inv, raw_token) =
        create_invitation(org.id, owner.id, "target@kampus.test", OrgRole::AdminEvent).await?;

    let wrong = create!(User::factory() {
        name: "Wrong Inertia",
        email: "wrong-in@kampus.test",
    })
    .await?;

    let res = app
        .post(&format!("/undangan/{raw_token}/terima"))
        .header("host", "ranavault.test")
        .header("x-inertia", "true")
        .acting_as(&wrong)
        .await;
    res.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn existing_member_accepting_open_invite_returns_conflict_without_log(
    app: Application,
) -> laravel::Result<()> {
    let (owner, org) = setup_owner("already-owner@kampus.test", true).await?;
    let member_user = create!(User::factory() {
        name: "Sudah Anggota",
        email: "sudah@kampus.test",
    })
    .await?;
    let (_inv, raw_token) =
        create_invitation(org.id, owner.id, "sudah@kampus.test", OrgRole::Verifikator).await?;

    create!(OrganizationMember {
        organization_id: org.id,
        user_id: member_user.id,
        peran: "admin_event",
    })
    .await?;

    let raw_res = app
        .post(&format!("/undangan/{raw_token}/terima"))
        .header("host", "ranavault.test")
        .acting_as(&member_user)
        .await;
    assert_eq!(raw_res.status().as_u16(), 409);

    let inertia_res = app
        .post(&format!("/undangan/{raw_token}/terima"))
        .header("host", "ranavault.test")
        .header("x-inertia", "true")
        .acting_as(&member_user)
        .await;
    inertia_res.assert_redirect();

    let joined_logs = ActivityLog::query()
        .filter(ActivityLog::organization_id.eq(org.id) & ActivityLog::aksi.eq("member.joined"))
        .count()
        .await?;
    assert_eq!(joined_logs, 0);

    let token_hash = hash_invitation_token(&raw_token);
    let inv = OrganizationInvitation::first_where(OrganizationInvitation::token_hash.eq(token_hash))
        .await?
        .expect("invite still present");
    assert!(inv.accepted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn invitation_link_uses_configured_app_url(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let (owner, org) = setup_owner("url-owner@kampus.test", true).await?;
    let expected_prefix = format!(
        "{}/undangan/",
        laravel::config().app.url.trim_end_matches('/')
    );

    let (_inv, raw_token) =
        create_invitation(org.id, owner.id, "port-check@kampus.test", OrgRole::AdminEvent).await?;

    let queued = mail.queued::<laravel::mail::Message>();
    assert_eq!(queued.len(), 1);
    let body = queued[0].text().unwrap_or_default();
    assert!(
        body.contains(&format!("{expected_prefix}{raw_token}")),
        "expected invite link to start with {expected_prefix}, got body: {body}"
    );

    Ok(())
}
