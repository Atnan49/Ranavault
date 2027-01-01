use laravel::db;
use laravel::mail::{self, Message};
use laravel::time::ToSpan;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::actions::activity::record_activity_tx;
use crate::models::{OrgRole, Organization, OrganizationInvitation};

const INVITATION_TTL_HOURS: i64 = 72;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum InviteError {
    #[error("Email tersebut sudah menjadi anggota organisasi ini.")]
    AlreadyMember,
    #[error("Undangan tidak ditemukan.")]
    NotFound,
    #[error("Email akun Anda tidak cocok dengan email undangan.")]
    EmailMismatch,
    #[error("Undangan sudah kedaluwarsa, dibatalkan, atau sudah dipakai.")]
    Unavailable,
    #[error("{0}")]
    Database(String),
}

impl From<laravel::Error> for InviteError {
    fn from(error: laravel::Error) -> Self {
        Self::Database(error.to_string())
    }
}

pub fn hash_invitation_token(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

pub async fn create_invitation(
    org_id: u64,
    inviter_id: u64,
    email: &str,
    role: OrgRole,
) -> Result<(OrganizationInvitation, String), InviteError> {
    let normalized_email = email.trim().to_ascii_lowercase();
    let org_id_i64 = org_id as i64;
    let inviter_i64 = inviter_id as i64;
    let role_str = role.as_str();
    let raw_token = laravel::str::random(43);
    let token_hash = hash_invitation_token(&raw_token);
    let now = laravel::now();
    let expires_at = now.clone() + INVITATION_TTL_HOURS.hours();

    let org = Organization::find_or_fail(org_id).await?;

    let inv_id: Result<u64, InviteError> = db::transaction(async |tx| {
        // Serialize open-invitation replacement per organization under READ COMMITTED.
        db::query!(tx, "SELECT id FROM organizations WHERE id = {org_id_i64} FOR UPDATE")
            .select_one()
            .await?;

        let already = db::query!(
            tx,
            "SELECT 1 FROM organization_members m INNER JOIN users u ON u.id = m.user_id WHERE m.organization_id = {org_id_i64} AND LOWER(u.email) = {normalized_email} LIMIT 1"
        )
        .select_one()
        .await?
        .is_some();
        if already {
            return Ok(Err(InviteError::AlreadyMember));
        }

        let cancelled = db::query!(
            tx,
            "UPDATE organization_invitations SET cancelled_at = {now}, updated_at = {now} WHERE organization_id = {org_id_i64} AND LOWER(email) = {normalized_email} AND accepted_at IS NULL AND cancelled_at IS NULL RETURNING id"
        )
        .select_one()
        .await?;

        if let Some(row) = cancelled {
            let old_id: i64 = row.try_get("id")?;
            record_activity_tx(
                tx,
                Some(org_id),
                Some(inviter_id),
                "member.invitation_cancelled",
                "organization_invitation",
                Some(old_id as u64),
                &format!("Undangan sebelumnya untuk {normalized_email} diganti"),
                json!({ "email": normalized_email }),
            )
            .await?;
        }

        let inserted = db::query!(
            tx,
            "INSERT INTO organization_invitations (organization_id, email, peran, token_hash, invited_by_user_id, expires_at, created_at, updated_at) VALUES ({org_id_i64}, {normalized_email}, {role_str}, {token_hash}, {inviter_i64}, {expires_at}, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("invitation insert returned no row"))?;
        let new_id: i64 = inserted.try_get("id")?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(inviter_id),
            "member.invited",
            "organization_invitation",
            Some(new_id as u64),
            &format!("Mengundang {normalized_email} sebagai {}", role.label()),
            json!({ "email": normalized_email, "peran": role_str }),
        )
        .await?;

        Ok(Ok(new_id as u64))
    })
    .await?;

    let inv_id = inv_id?;
    let invitation = OrganizationInvitation::find_or_fail(inv_id).await?;

    let cfg = laravel::config();
    let base_url = cfg.app.url.trim_end_matches('/');
    let link = if base_url.is_empty() {
        let app_domain = cfg
            .section::<crate::config::Domains>()
            .app_domain();
        format!("https://{app_domain}/undangan/{raw_token}")
    } else {
        format!("{base_url}/undangan/{raw_token}")
    };

    let message = Message::new()
        .subject(format!("Undangan panitia: {}", org.nama))
        .text(format!(
            "Anda diundang bergabung ke organisasi {} sebagai {}.\nTautan berlaku selama 72 jam:\n{link}",
            org.nama,
            role.label()
        ));

    // shortcut: mail::queue uses pool connection outside tx; owner can re-send or cancel if queueing fails
    let _ = mail::to(&normalized_email).queue(message).await?;

    Ok((invitation, raw_token))
}

pub async fn cancel_invitation(
    org_id: u64,
    actor_id: u64,
    invitation_id: u64,
) -> Result<(), InviteError> {
    let org_id_i64 = org_id as i64;
    let inv_id_i64 = invitation_id as i64;
    let now = laravel::now();

    let found: bool = db::transaction(async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE organization_invitations SET cancelled_at = {now}, updated_at = {now} WHERE id = {inv_id_i64} AND organization_id = {org_id_i64} AND accepted_at IS NULL AND cancelled_at IS NULL RETURNING email"
        )
        .select_one()
        .await?;

        let Some(row) = updated else {
            return Ok(false);
        };
        let email: String = row.try_get("email")?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_id),
            "member.invitation_cancelled",
            "organization_invitation",
            Some(invitation_id),
            &format!("Undangan untuk {email} dibatalkan"),
            json!({ "email": email }),
        )
        .await?;

        Ok(true)
    })
    .await?;

    if !found {
        return Err(InviteError::NotFound);
    }

    Ok(())
}

pub struct InvitationPreview {
    pub org_name: String,
    pub role_label: String,
    pub role: String,
    pub status: &'static str,
}

pub async fn load_invitation_preview(raw_token: &str) -> laravel::Result<Option<InvitationPreview>> {
    let token_hash = hash_invitation_token(raw_token);
    let row = db::query!(
        "SELECT i.peran, i.expires_at, i.accepted_at, i.cancelled_at, o.nama FROM organization_invitations i INNER JOIN organizations o ON o.id = i.organization_id WHERE i.token_hash = {token_hash} LIMIT 1"
    )
    .select_one()
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let org_name: String = row.try_get("nama")?;
    let peran: String = row.try_get("peran")?;
    let expires_at: laravel::time::Timestamp = row.try_get("expires_at")?;
    let accepted_at: Option<laravel::time::Timestamp> = row.try_get("accepted_at")?;
    let cancelled_at: Option<laravel::time::Timestamp> = row.try_get("cancelled_at")?;
    let now: laravel::time::Timestamp = laravel::now().into();

    let status = if accepted_at.is_some() {
        "sudah_dipakai"
    } else if cancelled_at.is_some() {
        "dibatalkan"
    } else if expires_at <= now {
        "kedaluwarsa"
    } else {
        "berlaku"
    };

    let role_label = OrgRole::parse(&peran)
        .map(|r| r.label().to_owned())
        .unwrap_or_else(|| peran.clone());

    Ok(Some(InvitationPreview {
        org_name,
        role_label,
        role: peran,
        status,
    }))
}

pub async fn accept_invitation(
    raw_token: &str,
    user_id: u64,
    user_email: &str,
) -> Result<u64, InviteError> {
    let token_hash = hash_invitation_token(raw_token);
    let normalized_email = user_email.trim().to_ascii_lowercase();
    let uid = user_id as i64;
    let now = laravel::now();

    let outcome: Result<u64, InviteError> = db::transaction(async |tx| {
        let Some(existing) = db::query!(
            tx,
            "SELECT id, organization_id, email, peran, expires_at, accepted_at, cancelled_at FROM organization_invitations WHERE token_hash = {token_hash} FOR UPDATE"
        )
        .select_one()
        .await?
        else {
            return Ok(Err(InviteError::NotFound));
        };

        let invite_email: String = existing.try_get("email")?;
        if invite_email.trim().to_ascii_lowercase() != normalized_email {
            return Ok(Err(InviteError::EmailMismatch));
        }

        let org_id: i64 = existing.try_get("organization_id")?;
        let expires_at: laravel::time::Timestamp = existing.try_get("expires_at")?;
        let accepted_at: Option<laravel::time::Timestamp> = existing.try_get("accepted_at")?;
        let cancelled_at: Option<laravel::time::Timestamp> = existing.try_get("cancelled_at")?;
        let now_ts: laravel::time::Timestamp = now.clone().into();

        if accepted_at.is_some() || cancelled_at.is_some() || expires_at <= now_ts {
            return Ok(Err(InviteError::Unavailable));
        }

        let already_member = db::query!(
            tx,
            "SELECT 1 FROM organization_members WHERE organization_id = {org_id} AND user_id = {uid} LIMIT 1"
        )
        .select_one()
        .await?
        .is_some();
        if already_member {
            return Ok(Err(InviteError::AlreadyMember));
        }

        let updated = db::query!(
            tx,
            "UPDATE organization_invitations SET accepted_at = {now}, updated_at = {now} WHERE token_hash = {token_hash} AND accepted_at IS NULL AND cancelled_at IS NULL AND expires_at > {now} RETURNING id, organization_id, peran"
        )
        .select_one()
        .await?;

        let Some(row) = updated else {
            return Ok(Err(InviteError::Unavailable));
        };

        let inv_id: i64 = row.try_get("id")?;
        let org_id: i64 = row.try_get("organization_id")?;
        let peran: String = row.try_get("peran")?;

        db::query!(
            tx,
            "INSERT INTO organization_members (organization_id, user_id, peran, created_at, updated_at) VALUES ({org_id}, {uid}, {peran}, {now}, {now}) ON CONFLICT (organization_id, user_id) DO NOTHING"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "UPDATE users SET email_verified_at = COALESCE(email_verified_at, {now}), updated_at = {now} WHERE id = {uid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id as u64),
            Some(user_id),
            "member.joined",
            "organization_invitation",
            Some(inv_id as u64),
            &format!("{normalized_email} bergabung ke organisasi"),
            json!({ "email": normalized_email, "peran": peran }),
        )
        .await?;

        Ok(Ok(org_id as u64))
    })
    .await?;

    outcome
}
