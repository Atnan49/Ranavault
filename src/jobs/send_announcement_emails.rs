use laravel::mail::{self, Address, Message};
use laravel::queue::{Queueable, job};
use serde_json::Value;

use crate::actions::announcements::{
    is_valid_simple_email, list_announcement_recipient_emails, sanitize_mail_header_text,
};
use crate::models::{Announcement, Event, EventSection};

#[derive(Queueable)]
pub struct SendAnnouncementEmails {
    pub announcement_id: u64,
}

#[job]
impl SendAnnouncementEmails {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(announcement) = Announcement::find(self.announcement_id).await? else {
            return Ok(());
        };
        if announcement.diarsipkan_pada.is_some() || announcement.diterbitkan_pada.is_none() {
            return Ok(());
        }

        let Some(event) = Event::find(announcement.event_id).await? else {
            return Ok(());
        };

        let recipients = list_announcement_recipient_emails(event.id).await?;
        if recipients.is_empty() {
            return Ok(());
        }

        let kontak = EventSection::first_where(
            EventSection::event_id.eq(event.id) & EventSection::jenis.eq("kontak"),
        )
        .await?;
        let reply_to = kontak
            .and_then(|s| {
                s.isi_json
                    .get("email")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(str::to_owned)
            })
            .filter(|email| is_valid_simple_email(email));

        let safe_event_name = sanitize_mail_header_text(&event.judul, 80);
        let safe_subject_title = sanitize_mail_header_text(&announcement.judul, 120);
        let from_email = {
            let cfg = laravel::config();
            cfg.mail.from.email().to_owned()
        };

        let display_from = if safe_event_name.is_empty() {
            "Ranavault".to_owned()
        } else {
            format!("{safe_event_name} via Ranavault")
        };
        let subject = format!("[{safe_event_name}] {safe_subject_title}");

        for recipient in recipients {
            let mut message = Message::new()
                .from(Address::new(&from_email).with_name(&display_from))
                .subject(&subject)
                .text(format!(
                    "Pengumuman resmi dari {safe_event_name}:\n\n{}\n\n{}\n",
                    announcement.judul, announcement.isi
                ));

            if let Some(ref rt) = reply_to {
                message = message.reply_to(rt.as_str());
            }

            // Queue per recipient so each email has its own retry + Resend Idempotency-Key.
            mail::to(&recipient).queue(message).await?;
        }

        Ok(())
    }
}
