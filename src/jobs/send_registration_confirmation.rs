use laravel::mail::{self, Address, Message};
use laravel::queue::{Queueable, job};

use crate::actions::announcements::sanitize_mail_header_text;
use crate::http::handlers::portal::{format_rupiah, portal_scheme};
use crate::jobs::{format_wib_ts, load_event_reply_to, resolve_event_mail_from};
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
        let Some(event) = Event::find(registration.event_id).await? else {
            return Ok(());
        };
        let reply_to = load_event_reply_to(event.id).await?;
        let (from_email, display_from) = resolve_event_mail_from(&event.judul);
        let safe_event_name = sanitize_mail_header_text(&event.judul, 80);

        let total = registration.harga_saat_daftar + registration.kode_unik;
        let total_str = format_rupiah(total);
        let deadline_str = format_wib_ts(registration.kedaluwarsa_pada);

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
                let login_note = if event.mode_akses_peserta == "dengan_akun" {
                    format!(
                        "\nAnda juga dapat mengaktifkan akun peserta atau masuk melalui:\n{scheme}://{}.{portal_base}/masuk\n",
                        event.subdomain
                    )
                } else {
                    String::new()
                };
                format!(
                    "\nPantau status & unggah bukti pembayaran di:\n{scheme}://{}.{portal_base}/status/{tok}\n{login_note}",
                    event.subdomain
                )
            })
            .unwrap_or_default();

        let body = if registration.status == "lunas" {
            format!(
                "Halo {},\n\nPendaftaran Anda untuk {safe_event_name} telah tercatat dan lunas (Gratis).\n{nomor_line}{status_line}",
                registration.nama
            )
        } else {
            let status_label = match registration.status.as_str() {
                "menunggu_bayar" => "menunggu pembayaran",
                "menunggu_verifikasi" => "menunggu verifikasi",
                "lunas" => "lunas",
                "ditolak" => "ditolak",
                "kedaluwarsa" => "kedaluwarsa",
                "dibatalkan" => "dibatalkan",
                other => other,
            };
            format!(
                "Halo {},\n\nPendaftaran Anda untuk {safe_event_name} tercatat dengan status {status_label}.\n{nomor_line}Total transfer tepat: {total_str}\nTenggat pembayaran: {deadline_str}\n{status_line}\nSelesaikan pembayaran sebelum tenggat agar kuota tetap aman.",
                registration.nama
            )
        };

        let mut message = Message::new()
            .from(Address::new(&from_email).with_name(&display_from))
            .subject(format!("Konfirmasi pendaftaran: {safe_event_name}"))
            .text(body);

        if let Some(ref rt) = reply_to {
            message = message.reply_to(rt.as_str());
        }

        mail::to(&registration.email).send(message).await?;

        Ok(())
    }
}
