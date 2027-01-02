use laravel::db;
use laravel::hash;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use crate::actions::announcements::is_valid_simple_email;
use crate::actions::events::{EventPhase, compute_event_phase};
use crate::models::{Event, Participant, Registration};

pub const MIN_PASSWORD_LEN: usize = 8;
pub const MAX_PASSWORD_LEN: usize = 200;
pub const TOKEN_TTL_MINUTES: i64 = 60;

#[derive(Debug)]
pub enum ParticipantAuthError {
    NotFound,
    Conflict(String),
    InvalidToken,
    InvalidCredentials,
    Validation(&'static str, String),
    Database(String),
}

#[derive(Debug)]
pub enum SignupOutcome {
    Created(Participant),
    NeutralNotice,
}

pub fn hash_participant_token(raw: &str) -> String {
    let digest = Sha256::digest(raw.trim().as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn generate_raw_token() -> String {
    laravel::str::random(43)
}

fn validate_password_pair(
    password: &str,
    password_confirmation: &str,
) -> Result<(), ParticipantAuthError> {
    let len = password.chars().count();
    if len < MIN_PASSWORD_LEN {
        return Err(ParticipantAuthError::Validation(
            "password",
            "Kata sandi minimal 8 karakter.".to_owned(),
        ));
    }
    if len > MAX_PASSWORD_LEN || password.len() > laravel::hash::MAX_PASSWORD_BYTES {
        return Err(ParticipantAuthError::Validation(
            "password",
            "Kata sandi terlalu panjang.".to_owned(),
        ));
    }
    if password != password_confirmation {
        return Err(ParticipantAuthError::Validation(
            "password_confirmation",
            "Konfirmasi kata sandi tidak cocok.".to_owned(),
        ));
    }
    Ok(())
}

async fn ensure_event_allows_account_auth(event_id: u64) -> Result<Event, ParticipantAuthError> {
    let event = Event::find(event_id)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
        .ok_or(ParticipantAuthError::NotFound)?;
    if event.mode_akses_peserta != "dengan_akun" {
        return Err(ParticipantAuthError::NotFound);
    }
    let phase = compute_event_phase(&event, laravel::now().timestamp());
    match phase {
        EventPhase::Draft | EventPhase::Blocked => Err(ParticipantAuthError::NotFound),
        EventPhase::Archived => Err(ParticipantAuthError::Conflict(
            "Event telah selesai dan diarsipkan.".to_owned(),
        )),
        EventPhase::Open | EventPhase::GraceReadOnly => Ok(event),
    }
}

async fn replace_token_and_dispatch(
    event_id: u64,
    participant_id: u64,
    email: &str,
    nama: &str,
    jenis: &str,
) -> Result<(), ParticipantAuthError> {
    let raw_token = generate_raw_token();
    let token_hash = hash_participant_token(&raw_token);
    let eid = event_id as i64;
    let pid = participant_id as i64;
    let now = laravel::now();
    let expires = now.clone() + TOKEN_TTL_MINUTES.minutes();

    db::transaction(async |tx| {
        db::query!(
            tx,
            "DELETE FROM participant_tokens WHERE participant_id = {pid} AND event_id = {eid} AND jenis = {jenis} AND digunakan_pada IS NULL"
        )
        .delete()
        .await?;
        db::query!(
            tx,
            "INSERT INTO participant_tokens (event_id, participant_id, jenis, token_hash, kedaluwarsa_pada, created_at) VALUES ({eid}, {pid}, {jenis}, {token_hash}, {expires}, {now})"
        )
        .statement()
        .await?;
        Ok::<(), laravel::Error>(())
    })
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;

    if let Err(err) = (crate::jobs::SendParticipantAuthEmail {
        event_id,
        email: email.to_owned(),
        nama: nama.to_owned(),
        token: raw_token,
        jenis: jenis.to_owned(),
    })
    .dispatch()
    .await
    {
        tracing::warn!(
            event_id,
            participant_id,
            jenis,
            error = %err,
            "failed to dispatch participant auth email"
        );
    }

    Ok(())
}

pub async fn signup_participant(
    event_id: u64,
    nama_raw: &str,
    email_raw: &str,
    whatsapp_raw: Option<&str>,
    asal_instansi_raw: Option<&str>,
    password: &str,
    password_confirmation: &str,
) -> Result<SignupOutcome, ParticipantAuthError> {
    let _event = ensure_event_allows_account_auth(event_id).await?;

    let nama = nama_raw.trim().to_owned();
    let email = email_raw.trim().to_ascii_lowercase();
    let whatsapp = whatsapp_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(32).collect::<String>());
    let asal_instansi = asal_instansi_raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(160).collect::<String>());

    if nama.is_empty() || nama.chars().count() > 120 {
        return Err(ParticipantAuthError::Validation(
            "nama",
            "Nama lengkap wajib diisi (maksimal 120 karakter).".to_owned(),
        ));
    }
    if !is_valid_simple_email(&email) {
        return Err(ParticipantAuthError::Validation(
            "email",
            "Format email tidak valid.".to_owned(),
        ));
    }
    validate_password_pair(password, password_confirmation)?;

    if let Some(existing) = Participant::first_where(
        Participant::event_id.eq(event_id) & Participant::email.eq(&email),
    )
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
    {
        // Anti-takeover: never overwrite password_hash (even when NULL from 4A).
        if existing.password_hash.is_none() {
            replace_token_and_dispatch(
                event_id,
                existing.id,
                &existing.email,
                &existing.nama,
                "aktivasi",
            )
            .await?;
        }
        return Ok(SignupOutcome::NeutralNotice);
    }

    let pw_hash = hash::make(password)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;
    let pw_hash_str = pw_hash.as_str().to_owned();
    let eid = event_id as i64;
    let now = laravel::now();

    let inserted = db::query!(
        "INSERT INTO participants (event_id, email, nama, whatsapp, asal_instansi, password_hash, created_at, updated_at) VALUES ({eid}, {email}, {nama}, {whatsapp}, {asal_instansi}, {pw_hash_str}, {now}, {now}) ON CONFLICT (event_id, email) DO NOTHING RETURNING id"
    )
    .select_one()
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;

    let Some(row) = inserted else {
        return Ok(SignupOutcome::NeutralNotice);
    };
    let pid: i64 = row
        .try_get("id")
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;
    let participant = Participant::find(pid as u64)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
        .ok_or(ParticipantAuthError::NotFound)?;

    Ok(SignupOutcome::Created(participant))
}

async fn run_dummy_password_check(password: &str) {
    static DUMMY_HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let dummy = match DUMMY_HASH.get() {
        Some(h) => h.clone(),
        None => {
            let h = hash::make("ranavault-dummy-timing-guard")
                .await
                .map(|h| h.as_str().to_owned())
                .unwrap_or_default();
            if !h.is_empty() {
                let _ = DUMMY_HASH.set(h.clone());
            }
            h
        }
    };
    if !dummy.is_empty() {
        let _ = hash::check(password, &dummy).await;
    }
}

pub async fn login_participant(
    event_id: u64,
    email_raw: &str,
    password: &str,
) -> Result<Participant, ParticipantAuthError> {
    let _event = ensure_event_allows_account_auth(event_id).await?;
    let email = email_raw.trim().to_ascii_lowercase();
    if !is_valid_simple_email(&email) || password.is_empty() {
        return Err(ParticipantAuthError::InvalidCredentials);
    }

    let Some(participant) = Participant::first_where(
        Participant::event_id.eq(event_id) & Participant::email.eq(&email),
    )
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
    else {
        run_dummy_password_check(password).await;
        return Err(ParticipantAuthError::InvalidCredentials);
    };

    let Some(ref stored_hash) = participant.password_hash else {
        run_dummy_password_check(password).await;
        return Err(ParticipantAuthError::InvalidCredentials);
    };

    if !hash::check(password, stored_hash).await {
        return Err(ParticipantAuthError::InvalidCredentials);
    }

    Ok(participant)
}

pub async fn request_password_reset_or_activation(
    event_id: u64,
    email_raw: &str,
) -> Result<(), ParticipantAuthError> {
    let _event = ensure_event_allows_account_auth(event_id).await?;
    let email = email_raw.trim().to_ascii_lowercase();
    if !is_valid_simple_email(&email) {
        return Ok(());
    }

    if let Some(participant) = Participant::first_where(
        Participant::event_id.eq(event_id) & Participant::email.eq(&email),
    )
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
    {
        let jenis = if participant.password_hash.is_none() {
            "aktivasi"
        } else {
            "reset_sandi"
        };
        replace_token_and_dispatch(
            event_id,
            participant.id,
            &participant.email,
            &participant.nama,
            jenis,
        )
        .await?;
    }

    Ok(())
}

pub async fn consume_token_and_set_password(
    event_id: u64,
    raw_token: &str,
    password: &str,
    password_confirmation: &str,
) -> Result<Participant, ParticipantAuthError> {
    let _event = ensure_event_allows_account_auth(event_id).await?;
    let tok = raw_token.trim();
    if tok.len() < 16 {
        return Err(ParticipantAuthError::InvalidToken);
    }
    validate_password_pair(password, password_confirmation)?;

    let token_hash = hash_participant_token(tok);
    let pw_hash = hash::make(password)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;
    let pw_hash_str = pw_hash.as_str().to_owned();
    let eid = event_id as i64;
    let now = laravel::now();

    let pid_opt: laravel::Result<Option<i64>> = db::transaction(async |tx| {
        let claimed = db::query!(
            tx,
            "UPDATE participant_tokens SET digunakan_pada = {now} WHERE event_id = {eid} AND token_hash = {token_hash} AND jenis IN ('aktivasi', 'reset_sandi') AND digunakan_pada IS NULL AND kedaluwarsa_pada > {now} RETURNING participant_id, jenis"
        )
        .select_one()
        .await?;

        let Some(row) = claimed else {
            return Ok(None);
        };
        let pid: i64 = row.try_get("participant_id")?;
        let jenis: String = row.try_get("jenis")?;

        if jenis == "aktivasi" {
            db::query!(
                tx,
                "UPDATE participants SET password_hash = {pw_hash_str}, email_terverifikasi_pada = COALESCE(email_terverifikasi_pada, {now}), updated_at = {now} WHERE id = {pid} AND event_id = {eid}"
            )
            .update()
            .await?;
        } else {
            db::query!(
                tx,
                "UPDATE participants SET password_hash = {pw_hash_str}, updated_at = {now} WHERE id = {pid} AND event_id = {eid}"
            )
            .update()
            .await?;
        }

        // Invalidate any other open tokens of the same participant.
        db::query!(
            tx,
            "UPDATE participant_tokens SET digunakan_pada = {now} WHERE participant_id = {pid} AND event_id = {eid} AND digunakan_pada IS NULL"
        )
        .update()
        .await?;

        Ok(Some(pid))
    })
    .await;

    let Some(pid) = pid_opt.map_err(|e| ParticipantAuthError::Database(e.to_string()))? else {
        return Err(ParticipantAuthError::InvalidToken);
    };

    Participant::find(pid as u64)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
        .ok_or(ParticipantAuthError::NotFound)
}

pub async fn activate_by_status_token(
    event_id: u64,
    status_token: &str,
    password: &str,
    password_confirmation: &str,
) -> Result<Participant, ParticipantAuthError> {
    let _event = ensure_event_allows_account_auth(event_id).await?;
    let tok = status_token.trim();
    if tok.is_empty() {
        return Err(ParticipantAuthError::NotFound);
    }
    validate_password_pair(password, password_confirmation)?;

    let reg = Registration::first_where(
        Registration::event_id.eq(event_id) & Registration::status_token.eq(Some(tok.to_owned())),
    )
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
    .ok_or(ParticipantAuthError::NotFound)?;

    let Some(participant_id) = reg.participant_id else {
        return Err(ParticipantAuthError::Conflict(
            "Pendaftaran ini tidak terhubung ke akun yang belum diaktifkan.".to_owned(),
        ));
    };

    let pw_hash = hash::make(password)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;
    let pw_hash_str = pw_hash.as_str().to_owned();
    let eid = event_id as i64;
    let pid = participant_id as i64;
    let now = laravel::now();

    let affected = db::transaction(async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE participants SET password_hash = {pw_hash_str}, email_terverifikasi_pada = COALESCE(email_terverifikasi_pada, {now}), updated_at = {now} WHERE id = {pid} AND event_id = {eid} AND password_hash IS NULL"
        )
        .update()
        .await?;
        if updated == 1 {
            db::query!(
                tx,
                "UPDATE participant_tokens SET digunakan_pada = {now} WHERE participant_id = {pid} AND event_id = {eid} AND digunakan_pada IS NULL"
            )
            .update()
            .await?;
        }
        Ok::<u64, laravel::Error>(updated)
    })
    .await
    .map_err(|e| ParticipantAuthError::Database(e.to_string()))?;

    if affected == 0 {
        return Err(ParticipantAuthError::Conflict(
            "Akun peserta untuk email ini sudah aktif. Silakan masuk lewat halaman Masuk Peserta."
                .to_owned(),
        ));
    }

    Participant::find(participant_id)
        .await
        .map_err(|e| ParticipantAuthError::Database(e.to_string()))?
        .ok_or(ParticipantAuthError::NotFound)
}
