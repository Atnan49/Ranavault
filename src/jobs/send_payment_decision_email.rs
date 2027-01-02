use laravel::mail::{self, Address, Message};
use laravel::queue::{Queueable, job};

use crate::actions::announcements::sanitize_mail_header_text;
use crate::http::handlers::portal::portal_scheme;
use crate::jobs::{load_event_reply_to, resolve_event_mail_from};
use crate::models::{Event, Payment, Registration};

#[derive(Queueable)]
pub struct SendPaymentDecisionEmail {
    pub payment_id: u64,
    pub approved: bool,
}

#[job]
impl SendPaymentDecisionEmail {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(payment) = Payment::find(self.payment_id).await? else {
            return Ok(());
        };
        let Some(registration) = Registration::find(payment.registration_id).await? else {
            return Ok(());
        };
        let Some(event) = Event::find(registration.event_id).await? else {
            return Ok(());
        };

        let reply_to = load_event_reply_to(event.id).await?;
        let (from_email, display_from) = resolve_event_mail_from(&event.judul);
        let safe_event_name = sanitize_mail_header_text(&event.judul, 80);

        let nomor_line = registration
            .nomor_pendaftaran
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|n| format!("Nomor pendaftaran: {n}\n"))
            .unwrap_or_default();

        let status_line = registration
            .status_token
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|tok| {
                let portal_base = laravel::config()
                    .section::<crate::config::Domains>()
                    .portal_base_domain();
                let scheme = portal_scheme();
                format!(
                    "\nLihat detail status di:\n{scheme}://{}.{portal_base}/status/{tok}\n",
                    event.subdomain
                )
            })
            .unwrap_or_default();

        let (subject, body) = if self.approved {
            (
                format!("Pembayaran disetujui: {safe_event_name}"),
                format!(
                    "Halo {},\n\nPembayaran Anda untuk {safe_event_name} telah diverifikasi dan disetujui oleh panitia.\n{nomor_line}{status_line}",
                    registration.nama
                ),
            )
        } else {
            let reason = payment
                .alasan_tolak
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Bukti pembayaran belum memenuhi ketentuan panitia.");
            (
                format!("Pembayaran ditolak: {safe_event_name}"),
                format!(
                    "Halo {},\n\nMohon maaf, bukti pembayaran Anda untuk {safe_event_name} belum dapat disetujui.\n{nomor_line}Alasan penolakan: {reason}\n\nKuota telah dilepas kembali. Anda dapat mendaftar ulang selama pendaftaran masih dibuka.{status_line}",
                    registration.nama
                ),
            )
        };

        let mut message = Message::new()
            .from(Address::new(&from_email).with_name(&display_from))
            .subject(subject)
            .text(body);

        if let Some(ref rt) = reply_to {
            message = message.reply_to(rt.as_str());
        }

        mail::to(&registration.email).send(message).await?;

        Ok(())
    }
}
