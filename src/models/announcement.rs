use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Announcement {
    pub id: u64,
    pub event_id: u64,
    pub judul: String,
    pub isi: String,
    #[default]
    pub akses: String,
    #[default]
    pub disematkan: bool,
    #[default]
    pub kirim_email: bool,
    pub diterbitkan_pada: Option<Timestamp>,
    pub email_dikirim_pada: Option<Timestamp>,
    pub diarsipkan_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
