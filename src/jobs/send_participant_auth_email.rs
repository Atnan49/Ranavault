use laravel::mail::{self, Address, Message};
use laravel::queue::{Queueable, job};

use crate::actions::announcements::sanitize_mail_header_text;
use crate::http::handlers::portal::portal_scheme;
use crate::jobs::{load_event_reply_to, resolve_event_mail_from};
use crate::models::Event;

#[derive(Queueable)]
pub struct SendParticipantAuthEmail {
    pub event_id: u64,
    pub email: String,
    pub nama: String,
    pub token: String,
    pub jenis: String,
}

#[job]
impl SendParticipantAuthEmail {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(event) = Event::find(self.event_id).await? else {
            return Ok(());
        };
        let reply_to = load_event_reply_to(event.id).await?;
        let (from_email, display_from) = resolve_event_mail_from(&event.judul);
        let safe_event_name = sanitize_mail_header_text(&event.judul, 80);
        let portal_base = laravel::config()
            .section::<crate::config::Domains>()
            .portal_base_domain();
        let scheme = portal_scheme();
        let link = format!(
            "{scheme}://{}.{portal_base}/reset-sandi-peserta/{}",
            event.subdomain, self.token
        );

        let (subject, heading, desc) = if self.jenis == "aktivasi" {
            (
                format!("Aktivasi akun peserta: {safe_event_name}"),
                "Aktivasi akun peserta Anda",
                "Email Anda sudah tercatat pada pendaftaran event ini. Gunakan tautan di bawah untuk menetapkan kata sandi dan mengakses dashboard peserta.",
            )
        } else {
            (
                format!("Atur ulang kata sandi peserta: {safe_event_name}"),
                "Atur ulang kata sandi peserta",
                "Kami menerima permintaan untuk mengatur ulang kata sandi akun peserta Anda.",
            )
        };

        let body = format!(
            "Halo {},\n\n{heading}\n{desc}\n\nBuka tautan berikut (berlaku 60 menit):\n{link}\n\nAbaikan email ini bila Anda tidak memintanya.",
            self.nama
        );

        let mut message = Message::new()
            .from(Address::new(&from_email).with_name(&display_from))
            .subject(subject)
            .text(body);

        if let Some(ref rt) = reply_to {
            message = message.reply_to(rt.as_str());
        }

        mail::to(&self.email).send(message).await?;
        Ok(())
    }
}
