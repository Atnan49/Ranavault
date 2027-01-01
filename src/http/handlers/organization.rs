use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Json, Response, StatusCode};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::http::middleware::current_active_org;
use crate::models::{ActivityLog, BrandKit, OrgRole, Organization, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateOrgProfileInput {
    #[validate(required, max_length(120))]
    pub nama: String,
    #[transform(lowercase)]
    #[validate(required, max_length(60))]
    pub slug: String,
    pub info_pembayaran: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBrandKitInput {
    pub nama_penyelenggara: Option<String>,
    #[validate(required, max_length(20))]
    pub warna_utama: String,
    #[validate(required, max_length(40))]
    pub font_pasangan: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateMemberRoleInput {
    #[validate(required)]
    pub peran: String,
}

pub async fn show() -> laravel::Result<Page> {
    let active = current_active_org()?;
    let org_id = active.id as i64;

    let brand_kit = BrandKit::first_where(BrandKit::organization_id.eq(active.id)).await?;

    let member_rows = db::query!(
        "SELECT m.id, m.user_id, m.peran, u.name, u.email FROM organization_members m INNER JOIN users u ON u.id = m.user_id WHERE m.organization_id = {org_id} ORDER BY m.id ASC"
    )
    .select()
    .await?;

    let mut members = Vec::with_capacity(member_rows.len());
    for row in member_rows {
        let id: i64 = row.try_get("id")?;
        let user_id: i64 = row.try_get("user_id")?;
        let peran: String = row.try_get("peran")?;
        let name: String = row.try_get("name")?;
        let email: String = row.try_get("email")?;
        let role_label = OrgRole::parse(&peran).map(|r| r.label()).unwrap_or(&peran);
        members.push(json!({
            "id": id as u64,
            "user_id": user_id as u64,
            "name": name,
            "email": email,
            "peran": peran,
            "peran_label": role_label,
        }));
    }

    let inv_rows = db::query!(
        "SELECT id, email, peran, expires_at FROM organization_invitations WHERE organization_id = {org_id} AND accepted_at IS NULL AND cancelled_at IS NULL ORDER BY id DESC"
    )
    .select()
    .await?;

    let now: laravel::time::Timestamp = laravel::now().into();
    let mut invitations = Vec::with_capacity(inv_rows.len());
    for row in inv_rows {
        let id: i64 = row.try_get("id")?;
        let email: String = row.try_get("email")?;
        let peran: String = row.try_get("peran")?;
        let expires_at: laravel::time::Timestamp = row.try_get("expires_at")?;
        let role_label = OrgRole::parse(&peran).map(|r| r.label()).unwrap_or(&peran);
        invitations.push(json!({
            "id": id as u64,
            "email": email,
            "peran": peran,
            "peran_label": role_label,
            "expires_at": expires_at.to_string(),
            "is_expired": expires_at <= now,
        }));
    }

    let log_rows = ActivityLog::query()
        .filter(ActivityLog::organization_id.eq(Some(active.id)))
        .order_by(ActivityLog::created_at.desc())
        .limit(50)
        .get()
        .await?;

    let logs: Vec<_> = log_rows
        .into_iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "aksi": entry.aksi,
                "ringkasan": entry.ringkasan,
                "created_at": entry.created_at.to_string(),
            })
        })
        .collect();

    Ok(inertia::render(
        "Dashboard/Organisasi",
        props! {
            "organization" => json!({
                "id": active.id,
                "nama": active.nama,
                "slug": active.slug,
                "info_pembayaran": active.info_pembayaran,
            }),
            "brandKit" => json!({
                "nama_penyelenggara": brand_kit.as_ref().and_then(|b| b.nama_penyelenggara.clone()),
                "warna_utama": brand_kit.as_ref().map(|b| b.warna_utama.clone()).unwrap_or_else(|| "#2F5BD8".to_owned()),
                "font_pasangan": brand_kit.as_ref().map(|b| b.font_pasangan.clone()).unwrap_or_else(|| "inter".to_owned()),
            }),
            "members" => members,
            "invitations" => invitations,
            "logs" => logs,
        },
    ))
}

pub async fn update_profile(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<UpdateOrgProfileInput>,
) -> laravel::Result<Redirect> {
    let active = current_active_org()?;
    let slug = input.slug.trim().ascii().slug();
    if slug.is_empty() {
        invalid!(slug => "Slug organisasi tidak valid.");
    }

    let taken = Organization::first_where(Organization::slug.eq(&slug) & Organization::id.ne(active.id))
        .await?
        .is_some();
    if taken {
        invalid!(slug => "Slug organisasi sudah digunakan.");
    }

    let nama = input.nama.trim().to_owned();
    let info = input
        .info_pembayaran
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
    if let Some(ref text) = info
        && text.chars().count() > 2000
    {
        invalid!(info_pembayaran => "Info pembayaran maksimal 2000 karakter.");
    }
    let org_id = active.id as i64;
    let now = laravel::now();

    let updated = db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE organizations SET nama = {nama}, slug = {slug}, info_pembayaran = {info}, updated_at = {now} WHERE id = {org_id}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(active.id),
            Some(user.id),
            "org.updated",
            "organization",
            Some(active.id),
            &format!("Profil organisasi \"{nama}\" diperbarui"),
            json!({ "slug": slug }),
        )
        .await
    })
    .await;

    if let Err(err) = updated {
        if db::is_unique_violation(&err) && err.to_string().contains("organizations_slug") {
            invalid!(slug => "Slug organisasi sudah digunakan.");
        }
        return Err(err);
    }

    Ok(Redirect::back().with("status", "Profil organisasi diperbarui."))
}

pub async fn update_brand_kit(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<UpdateBrandKitInput>,
) -> laravel::Result<Redirect> {
    let active = current_active_org()?;
    let color = input.warna_utama.trim().to_owned();
    let valid_hex = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid_hex {
        invalid!(warna_utama => "Gunakan format warna hex seperti #2F5BD8.");
    }

    let font = input.font_pasangan.trim().to_ascii_lowercase();
    if !matches!(font.as_str(), "inter" | "geist" | "instrument_serif") {
        invalid!(font_pasangan => "Pilihan font yang didukung: inter, geist, atau instrument_serif.");
    }

    let penyelenggara = input
        .nama_penyelenggara
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
    if let Some(ref text) = penyelenggara
        && text.chars().count() > 255
    {
        invalid!(nama_penyelenggara => "Nama penyelenggara maksimal 255 karakter.");
    }
    let org_id = active.id as i64;
    let now = laravel::now();

    db::transaction(async |tx| {
        db::query!(
            tx,
            "INSERT INTO brand_kits (organization_id, nama_penyelenggara, warna_utama, font_pasangan, created_at, updated_at) VALUES ({org_id}, {penyelenggara}, {color}, {font}, {now}, {now}) ON CONFLICT (organization_id) DO UPDATE SET nama_penyelenggara = EXCLUDED.nama_penyelenggara, warna_utama = EXCLUDED.warna_utama, font_pasangan = EXCLUDED.font_pasangan, updated_at = EXCLUDED.updated_at"
        )
        .statement()
        .await?;

        record_activity_tx(
            tx,
            Some(active.id),
            Some(user.id),
            "brand_kit.updated",
            "brand_kit",
            Some(active.id),
            "Identitas bawaan organisasi diperbarui",
            json!({ "warna_utama": color, "font_pasangan": font }),
        )
        .await
    })
    .await?;

    Ok(Redirect::back().with("status", "Identitas bawaan organisasi diperbarui."))
}

enum MemberMutationOutcome {
    Updated,
    Unchanged,
    NotFound,
    LastOwner,
}

pub async fn update_member_role(
    Authenticated(user): Authenticated<User>,
    Params(member_id): Params<u64>,
    headers: laravel::http::HeaderMap,
    Valid(input): Valid<UpdateMemberRoleInput>,
) -> laravel::Result<Response> {
    let is_inertia = headers.contains_key("x-inertia");
    let active = current_active_org()?;
    let Some(new_role) = OrgRole::parse(&input.peran) else {
        invalid!(peran => "Peran tidak valid.");
    };

    let org_id = active.id as i64;
    let mid = member_id as i64;
    let now = laravel::now();

    let outcome = db::transaction(async |tx| {
        // Serialize owner-count checks per organization under READ COMMITTED.
        db::query!(tx, "SELECT id FROM organizations WHERE id = {org_id} FOR UPDATE")
            .select_one()
            .await?;

        let Some(row) = db::query!(
            tx,
            "SELECT peran, user_id FROM organization_members WHERE id = {mid} AND organization_id = {org_id}"
        )
        .select_one()
        .await?
        else {
            return Ok(MemberMutationOutcome::NotFound);
        };

        let current_role: String = row.try_get("peran")?;
        let target_user_id: i64 = row.try_get("user_id")?;

        if current_role == new_role.as_str() {
            return Ok(MemberMutationOutcome::Unchanged);
        }

        if current_role == OrgRole::Pemilik.as_str() && new_role != OrgRole::Pemilik {
            let cnt_row = db::query!(
                tx,
                "SELECT COUNT(*) AS cnt FROM organization_members WHERE organization_id = {org_id} AND peran = 'pemilik'"
            )
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg("failed to count owners"))?;
            let owner_count: i64 = cnt_row.try_get("cnt")?;
            if owner_count <= 1 {
                return Ok(MemberMutationOutcome::LastOwner);
            }
        }

        let role_str = new_role.as_str();
        db::query!(
            tx,
            "UPDATE organization_members SET peran = {role_str}, updated_at = {now} WHERE id = {mid} AND organization_id = {org_id}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(active.id),
            Some(user.id),
            "member.role_updated",
            "organization_member",
            Some(member_id),
            &format!("Peran anggota diubah menjadi {}", new_role.label()),
            json!({ "target_user_id": target_user_id, "peran": role_str }),
        )
        .await?;

        Ok(MemberMutationOutcome::Updated)
    })
    .await?;

    match outcome {
        MemberMutationOutcome::NotFound => Err(laravel::abort(404)),
        MemberMutationOutcome::Unchanged => Ok(Redirect::back().into_response()),
        MemberMutationOutcome::LastOwner => {
            let msg = "Organisasi wajib memiliki minimal satu pemilik.";
            if is_inertia {
                Ok(Redirect::back().with("status", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        MemberMutationOutcome::Updated => {
            Ok(Redirect::back().with("status", "Peran anggota diperbarui.").into_response())
        }
    }
}

pub async fn remove_member(
    Authenticated(user): Authenticated<User>,
    Params(member_id): Params<u64>,
    request: Request,
) -> laravel::Result<Response> {
    let is_inertia = request.header("x-inertia").is_some();
    let active = current_active_org()?;
    let org_id = active.id as i64;
    let mid = member_id as i64;

    let outcome = db::transaction(async |tx| {
        db::query!(tx, "SELECT id FROM organizations WHERE id = {org_id} FOR UPDATE")
            .select_one()
            .await?;

        let Some(row) = db::query!(
            tx,
            "SELECT peran, user_id FROM organization_members WHERE id = {mid} AND organization_id = {org_id}"
        )
        .select_one()
        .await?
        else {
            return Ok(MemberMutationOutcome::NotFound);
        };

        let current_role: String = row.try_get("peran")?;
        let target_user_id: i64 = row.try_get("user_id")?;

        if current_role == OrgRole::Pemilik.as_str() {
            let cnt_row = db::query!(
                tx,
                "SELECT COUNT(*) AS cnt FROM organization_members WHERE organization_id = {org_id} AND peran = 'pemilik'"
            )
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg("failed to count owners"))?;
            let owner_count: i64 = cnt_row.try_get("cnt")?;
            if owner_count <= 1 {
                return Ok(MemberMutationOutcome::LastOwner);
            }
        }

        db::query!(
            tx,
            "DELETE FROM organization_members WHERE id = {mid} AND organization_id = {org_id}"
        )
        .delete()
        .await?;

        record_activity_tx(
            tx,
            Some(active.id),
            Some(user.id),
            "member.removed",
            "organization_member",
            Some(member_id),
            "Anggota dikeluarkan dari organisasi",
            json!({ "target_user_id": target_user_id }),
        )
        .await?;

        Ok(MemberMutationOutcome::Updated)
    })
    .await?;

    match outcome {
        MemberMutationOutcome::NotFound => Err(laravel::abort(404)),
        MemberMutationOutcome::Unchanged => Ok(Redirect::back().into_response()),
        MemberMutationOutcome::LastOwner => {
            let msg = "Organisasi wajib memiliki minimal satu pemilik.";
            if is_inertia {
                Ok(Redirect::back().with("status", msg).into_response())
            } else {
                Ok(Response::new(Json(json!({ "message": msg })))
                    .with_status(StatusCode::CONFLICT))
            }
        }
        MemberMutationOutcome::Updated => {
            Ok(Redirect::back().with("status", "Anggota dikeluarkan.").into_response())
        }
    }
}
