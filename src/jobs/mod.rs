mod release_expired_registrations;
mod send_announcement_emails;
mod send_participant_auth_email;
mod send_payment_decision_email;
mod send_registration_confirmation;

use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

use crate::actions::announcements::{is_valid_simple_email, sanitize_mail_header_text};
use crate::models::EventSection;

pub use release_expired_registrations::ReleaseExpiredRegistrations;
pub use send_announcement_emails::SendAnnouncementEmails;
pub use send_participant_auth_email::SendParticipantAuthEmail;
pub use send_payment_decision_email::SendPaymentDecisionEmail;
pub use send_registration_confirmation::SendRegistrationConfirmation;

pub fn resolve_event_mail_from(event_title: &str) -> (String, String) {
    let safe_event_name = sanitize_mail_header_text(event_title, 80);
    let cfg = laravel::config();
    let fallback = cfg.mail.from.email();
    let email = cfg.section::<crate::config::MailSenders>().info_email(fallback);
    let display = if safe_event_name.is_empty() {
        "Ranavault".to_owned()
    } else {
        format!("{safe_event_name} via Ranavault")
    };
    (email, display)
}

pub async fn load_event_reply_to(event_id: u64) -> laravel::Result<Option<String>> {
    let kontak = EventSection::first_where(
        EventSection::event_id.eq(event_id) & EventSection::jenis.eq("kontak"),
    )
    .await?;
    Ok(kontak
        .and_then(|s| {
            s.isi_json
                .get("email")
                .and_then(Value::as_str)
                .map(str::trim)
                .map(str::to_owned)
        })
        .filter(|email| is_valid_simple_email(email)))
}

pub fn format_wib_ts(ts: Timestamp) -> String {
    let wib = ts + 7.hours();
    let raw = wib.to_string();
    // Timestamp Display formats as ISO-8601 UTC (`YYYY-MM-DDTHH:MM:...`).
    if raw.len() >= 16 {
        let year = &raw[0..4];
        let month = match &raw[5..7] {
            "01" => "Jan",
            "02" => "Feb",
            "03" => "Mar",
            "04" => "Apr",
            "05" => "Mei",
            "06" => "Jun",
            "07" => "Jul",
            "08" => "Agu",
            "09" => "Sep",
            "10" => "Okt",
            "11" => "Nov",
            "12" => "Des",
            other => other,
        };
        let day = raw[8..10].trim_start_matches('0');
        let day = if day.is_empty() { "0" } else { day };
        let hhmm = &raw[11..16];
        return format!("{day} {month} {year}, {hhmm} WIB");
    }
    format!("{raw} WIB")
}
