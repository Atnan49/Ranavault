use laravel::db;
use serde_json::json;

use crate::actions::activity::record_activity_tx;
use crate::actions::events::{EventActionError, ensure_editable, load_org_event};
use crate::models::Announcement;

#[derive(Debug)]
pub enum AnnouncementError {
    NotFound,
    Validation(&'static str, String),
    Conflict(String),
    Database(String),
}

#[derive(Debug, Clone)]
pub struct AnnouncementInput {
    pub judul: String,
    pub isi: String,
    pub akses: String,
    pub disematkan: bool,
    pub kirim_email: bool,
    pub terbitkan: bool,
}

fn map_event_err(err: EventActionError) -> AnnouncementError {
    match err {
        EventActionError::NotFound => AnnouncementError::NotFound,
        EventActionError::Validation(f, m) => AnnouncementError::Validation(f, m),
        EventActionError::Conflict(m) => AnnouncementError::Conflict(m),
        EventActionError::Forbidden(m) => AnnouncementError::Conflict(m.to_owned()),
        EventActionError::Database(m) => AnnouncementError::Database(m),
    }
}

pub fn sanitize_mail_header_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_chars)
        .collect()
}

pub fn is_valid_simple_email(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.len() > 254 || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    if local.is_empty()
        || local.len() > 64
        || local.chars().any(|c| matches!(c, '<' | '>' | '"' | '\'' | '&'))
        || domain.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.iter().any(|l| {
        l.is_empty()
            || l.len() > 63
            || l.starts_with('-')
            || l.ends_with('-')
            || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }) {
        return false;
    }
    labels.last().is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
}

pub async fn count_announcement_recipients_for_akses(
    event_id: u64,
    akses: &str,
) -> laravel::Result<i64> {
    let eid = event_id as i64;
    let only_lunas = akses.trim().eq_ignore_ascii_case("peserta");
    let row = if only_lunas {
        db::query!(
            "SELECT COUNT(DISTINCT LOWER(BTRIM(email))) AS cnt
             FROM registrations
             WHERE event_id = {eid}
               AND status = 'lunas'
               AND kuota_dilepas_pada IS NULL"
        )
        .select_one()
        .await?
    } else {
        db::query!(
            "SELECT COUNT(DISTINCT LOWER(BTRIM(email))) AS cnt
             FROM registrations
             WHERE event_id = {eid}
               AND status NOT IN ('kedaluwarsa', 'dibatalkan', 'ditolak')
               AND kuota_dilepas_pada IS NULL"
        )
        .select_one()
        .await?
    }
    .ok_or_else(|| laravel::Error::msg("recipient count returned no row"))?;
    row.try_get("cnt").map_err(Into::into)
}

pub async fn list_announcement_recipient_emails_for_akses(
    event_id: u64,
    akses: &str,
) -> laravel::Result<Vec<String>> {
    let eid = event_id as i64;
    let only_lunas = akses.trim().eq_ignore_ascii_case("peserta");
    let rows = if only_lunas {
        db::query!(
            "SELECT DISTINCT LOWER(BTRIM(email)) AS email
             FROM registrations
             WHERE event_id = {eid}
               AND status = 'lunas'
               AND kuota_dilepas_pada IS NULL
             ORDER BY LOWER(BTRIM(email)) ASC"
        )
        .select()
        .await?
    } else {
        db::query!(
            "SELECT DISTINCT LOWER(BTRIM(email)) AS email
             FROM registrations
             WHERE event_id = {eid}
               AND status NOT IN ('kedaluwarsa', 'dibatalkan', 'ditolak')
               AND kuota_dilepas_pada IS NULL
             ORDER BY LOWER(BTRIM(email)) ASC"
        )
        .select()
        .await?
    };

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let email: String = row.try_get("email")?;
        if is_valid_simple_email(&email) {
            out.push(email);
        }
    }
    Ok(out)
}

pub async fn count_announcement_recipients(event_id: u64) -> laravel::Result<i64> {
    count_announcement_recipients_for_akses(event_id, "umum").await
}

pub async fn list_announcement_recipient_emails(event_id: u64) -> laravel::Result<Vec<String>> {
    list_announcement_recipient_emails_for_akses(event_id, "umum").await
}

fn validate_input(input: &AnnouncementInput) -> Result<(String, String, String), AnnouncementError> {
    let judul = input.judul.trim().to_owned();
    if judul.is_empty() || judul.chars().count() > 140 {
        return Err(AnnouncementError::Validation(
            "judul",
            "Judul pengumuman wajib diisi (maksimal 140 karakter).".to_owned(),
        ));
    }
    let isi = input.isi.trim().to_owned();
    if isi.is_empty() || isi.chars().count() > 5000 {
        return Err(AnnouncementError::Validation(
            "isi",
            "Isi pengumuman wajib diisi (maksimal 5000 karakter).".to_owned(),
        ));
    }
    let akses = input.akses.trim().to_ascii_lowercase();
    if !matches!(akses.as_str(), "umum" | "peserta") {
        return Err(AnnouncementError::Validation(
            "akses",
            "Akses pengumuman harus umum atau peserta.".to_owned(),
        ));
    }
    Ok((judul, isi, akses))
}

pub async fn create_announcement(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
    input: AnnouncementInput,
) -> Result<Announcement, AnnouncementError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;
    let (judul, isi, akses) = validate_input(&input)?;

    let eid = event_id as i64;
    let disematkan = input.disematkan;
    let kirim_email = input.kirim_email;
    let now = laravel::now();
    let diterbitkan_pada = if input.terbitkan { Some(now.clone()) } else { None };

    let ann_id: u64 = db::transaction(async |tx| {
        let row = db::query!(
            tx,
            "INSERT INTO announcements (event_id, judul, isi, akses, disematkan, kirim_email, diterbitkan_pada, created_at, updated_at) VALUES ({eid}, {judul}, {isi}, {akses}, {disematkan}, {kirim_email}, {diterbitkan_pada}, {now}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("announcement insert returned no id"))?;
        let id: i64 = row.try_get("id")?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "announcement.created",
            "announcement",
            Some(id as u64),
            &format!("Pengumuman \"{judul}\" dibuat"),
            json!({ "event_id": event_id, "akses": akses, "terbit": input.terbitkan }),
        )
        .await?;

        Ok::<u64, laravel::Error>(id as u64)
    })
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    Announcement::find(ann_id)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?
        .ok_or(AnnouncementError::NotFound)
}

pub async fn update_announcement(
    org_id: u64,
    event_id: u64,
    ann_id: u64,
    actor_user_id: u64,
    input: AnnouncementInput,
) -> Result<Announcement, AnnouncementError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;
    let (judul, isi, akses) = validate_input(&input)?;

    let existing = Announcement::first_where(
        Announcement::id.eq(ann_id) & Announcement::event_id.eq(event_id),
    )
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?
    .ok_or(AnnouncementError::NotFound)?;

    if existing.diarsipkan_pada.is_some() {
        return Err(AnnouncementError::Validation(
            "status",
            "Pengumuman yang sudah diarsipkan tidak dapat diubah.".to_owned(),
        ));
    }

    let now = laravel::now();
    let diterbitkan_pada = if input.terbitkan {
        existing.diterbitkan_pada.or(Some(now.clone().into()))
    } else if existing.email_dikirim_pada.is_none() {
        None
    } else {
        existing.diterbitkan_pada
    };
    let aid = ann_id as i64;
    let eid = event_id as i64;
    let disematkan = input.disematkan;
    let kirim_email = input.kirim_email;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE announcements SET judul = {judul}, isi = {isi}, akses = {akses}, disematkan = {disematkan}, kirim_email = {kirim_email}, diterbitkan_pada = {diterbitkan_pada}, updated_at = {now} WHERE id = {aid} AND event_id = {eid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "announcement.updated",
            "announcement",
            Some(ann_id),
            &format!("Pengumuman \"{judul}\" diperbarui"),
            json!({ "event_id": event_id }),
        )
        .await
    })
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    Announcement::find(ann_id)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?
        .ok_or(AnnouncementError::NotFound)
}

pub async fn archive_announcement(
    org_id: u64,
    event_id: u64,
    ann_id: u64,
    actor_user_id: u64,
) -> Result<(), AnnouncementError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let existing = Announcement::first_where(
        Announcement::id.eq(ann_id) & Announcement::event_id.eq(event_id),
    )
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?
    .ok_or(AnnouncementError::NotFound)?;

    let aid = ann_id as i64;
    let eid = event_id as i64;
    let now = laravel::now();
    let judul = existing.judul;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE announcements SET diarsipkan_pada = {now}, updated_at = {now} WHERE id = {aid} AND event_id = {eid}"
        )
        .update()
        .await?;

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "announcement.archived",
            "announcement",
            Some(ann_id),
            &format!("Pengumuman \"{judul}\" diarsipkan"),
            json!({ "event_id": event_id }),
        )
        .await
    })
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    Ok(())
}

pub async fn claim_and_dispatch_announcement_email(
    org_id: u64,
    event_id: u64,
    ann_id: u64,
    actor_user_id: u64,
) -> Result<i64, AnnouncementError> {
    let event = load_org_event(org_id, event_id).await.map_err(map_event_err)?;
    ensure_editable(&event).map_err(map_event_err)?;

    let existing = Announcement::first_where(
        Announcement::id.eq(ann_id) & Announcement::event_id.eq(event_id),
    )
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?
    .ok_or(AnnouncementError::NotFound)?;

    if existing.diarsipkan_pada.is_some() {
        return Err(AnnouncementError::Validation(
            "status",
            "Pengumuman yang sudah diarsipkan tidak dapat dikirim lewat email.".to_owned(),
        ));
    }
    if existing.diterbitkan_pada.is_none() {
        return Err(AnnouncementError::Validation(
            "status",
            "Terbitkan pengumuman terlebih dahulu sebelum mengirim email.".to_owned(),
        ));
    }

    let recipients = count_announcement_recipients_for_akses(event_id, &existing.akses)
        .await
        .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    if recipients <= 0 {
        return Err(AnnouncementError::Validation(
            "penerima",
            "Belum ada peserta aktif yang dapat menerima email pengumuman.".to_owned(),
        ));
    }

    let aid = ann_id as i64;
    let eid = event_id as i64;
    let now = laravel::now();
    let judul = existing.judul.clone();

    let claimed = db::transaction(async |tx| {
        let affected = db::query!(
            tx,
            "UPDATE announcements
             SET email_dikirim_pada = {now}, kirim_email = TRUE, updated_at = {now}
             WHERE id = {aid}
               AND event_id = {eid}
               AND diterbitkan_pada IS NOT NULL
               AND diarsipkan_pada IS NULL
               AND email_dikirim_pada IS NULL"
        )
        .update()
        .await?;

        if affected == 1 {
            record_activity_tx(
                tx,
                Some(org_id),
                Some(actor_user_id),
                "announcement.email_dispatched",
                "announcement",
                Some(ann_id),
                &format!("Email pengumuman \"{judul}\" diantrekan ke {recipients} penerima"),
                json!({ "event_id": event_id, "recipients": recipients }),
            )
            .await?;
        }

        Ok::<u64, laravel::Error>(affected)
    })
    .await
    .map_err(|e| AnnouncementError::Database(e.to_string()))?;

    if claimed == 0 {
        return Err(AnnouncementError::Conflict(
            "Email untuk pengumuman ini sudah pernah dikirim.".to_owned(),
        ));
    }

    if let Err(err) = (crate::jobs::SendAnnouncementEmails {
        announcement_id: ann_id,
    })
    .dispatch()
    .await
    {
        // Compensate claim so the organizer can retry if enqueue fails.
        let _ = db::query!(
            "UPDATE announcements SET email_dikirim_pada = NULL, kirim_email = FALSE WHERE id = {aid} AND event_id = {eid}"
        )
        .update()
        .await;
        return Err(AnnouncementError::Database(err.to_string()));
    }

    Ok(recipients)
}
