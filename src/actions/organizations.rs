use laravel::db::{self, Transaction};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::models::OrgRole;

fn normalize_slug_base(base: &str) -> String {
    let slug = base.trim().ascii().slug();
    if slug.is_empty() {
        "organisasi".to_owned()
    } else {
        slug.chars().take(60).collect()
    }
}

pub async fn unique_org_slug(base: &str) -> laravel::Result<String> {
    let stem = normalize_slug_base(base);
    let mut candidate = stem.clone();
    let mut suffix = 2u32;

    loop {
        let exists = db::query!("SELECT 1 FROM organizations WHERE slug = {candidate} LIMIT 1")
            .select_one()
            .await?
            .is_some();
        if !exists {
            return Ok(candidate);
        }
        if suffix <= 20 {
            candidate = format!("{stem}-{suffix}");
            suffix += 1;
        } else {
            let rand_part = laravel::str::random(6).to_ascii_lowercase();
            candidate = format!("{stem}-{rand_part}");
        }
    }
}

pub async fn unique_org_slug_tx(tx: &mut Transaction<'_>, base: &str) -> laravel::Result<String> {
    let stem = normalize_slug_base(base);
    let mut candidate = stem.clone();
    let mut suffix = 2u32;

    loop {
        let exists = db::query!(tx, "SELECT 1 FROM organizations WHERE slug = {candidate} LIMIT 1")
            .select_one()
            .await?
            .is_some();
        if !exists {
            return Ok(candidate);
        }
        if suffix <= 20 {
            candidate = format!("{stem}-{suffix}");
            suffix += 1;
        } else {
            let rand_part = laravel::str::random(6).to_ascii_lowercase();
            candidate = format!("{stem}-{rand_part}");
        }
    }
}

pub async fn create_personal_organization_tx(
    tx: &mut Transaction<'_>,
    user_id: u64,
    user_name: &str,
) -> laravel::Result<u64> {
    let org_name = if user_name.trim().is_empty() {
        "Organisasi Saya"
    } else {
        user_name.trim()
    };
    let slug = unique_org_slug_tx(tx, org_name).await?;
    let now = laravel::now();

    let row = db::query!(
        tx,
        "INSERT INTO organizations (nama, slug, info_pembayaran, created_at, updated_at) VALUES ({org_name}, {slug}, NULL, {now}, {now}) RETURNING id"
    )
    .select_one()
    .await?
    .ok_or_else(|| laravel::Error::msg("organization insert returned no row"))?;
    let org_id: i64 = row.try_get("id")?;
    let org_id_u64 = org_id as u64;

    db::query!(
        tx,
        "INSERT INTO brand_kits (organization_id, nama_penyelenggara, warna_utama, font_pasangan, created_at, updated_at) VALUES ({org_id}, {org_name}, '#2F5BD8', 'inter', {now}, {now})"
    )
    .statement()
    .await?;

    let owner_role = OrgRole::Pemilik.as_str();
    let uid = user_id as i64;
    db::query!(
        tx,
        "INSERT INTO organization_members (organization_id, user_id, peran, created_at, updated_at) VALUES ({org_id}, {uid}, {owner_role}, {now}, {now})"
    )
    .statement()
    .await?;

    record_activity_tx(
        tx,
        Some(org_id_u64),
        Some(user_id),
        "org.created",
        "organization",
        Some(org_id_u64),
        &format!("Organisasi \"{org_name}\" dibuat"),
        json!({ "slug": slug }),
    )
    .await?;

    Ok(org_id_u64)
}
