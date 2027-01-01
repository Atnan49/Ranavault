use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct EventReport {
    pub id: u64,
    pub event_id: u64,
    pub kategori_alasan: String,
    pub alasan: String,
    pub pelapor_email: Option<String>,
    pub ip_hash: Option<String>,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
}
