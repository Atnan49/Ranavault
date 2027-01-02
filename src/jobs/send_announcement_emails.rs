use laravel::mail::{self, Address, Message};
use laravel::queue::{Queueable, job};

use crate::actions::announcements::{
    list_announcement_recipient_emails_for_akses, sanitize_mail_header_text,
};
use crate::jobs::{load_event_reply_to, resolve_event_mail_from};
use crate::models::{Announcement, Event};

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

        let recipients =
            list_announcement_recipient_emails_for_akses(event.id, &announcement.akses).await?;
        if recipients.is_empty() {
            return Ok(());
        }

        let reply_to = load_event_reply_to(event.id).await?;
        let safe_event_name = sanitize_mail_header_text(&event.judul, 80);
        let safe_subject_title = sanitize_mail_header_text(&announcement.judul, 120);
        let (from_email, display_from) = resolve_event_mail_from(&event.judul);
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
