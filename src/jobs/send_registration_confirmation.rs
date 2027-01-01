use laravel::mail::{self, Message};
use laravel::queue::{Queueable, job};

use crate::models::{Event, Registration};

#[derive(Queueable)]
pub struct SendRegistrationConfirmation {
    pub registration_id: u64,
}

#[job]
impl SendRegistrationConfirmation {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(registration) = Registration::find(self.registration_id).await? else {
            return Ok(());
        };
        let event = Event::find_or_fail(registration.event_id).await?;

        let message = Message::new()
            .subject(format!("Konfirmasi pendaftaran: {}", event.judul))
            .text(format!(
                "Halo {}, pendaftaran Anda untuk {} tercatat dengan status {}. Selesaikan pembayaran sebelum tenggat agar kuota tetap aman.",
                registration.nama, event.judul, registration.status
            ));

        mail::to(&registration.email).send(message).await?;

        Ok(())
    }
}
