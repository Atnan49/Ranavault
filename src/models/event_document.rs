use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct EventDocument {
    pub id: u64,
    pub event_id: u64,
    pub media_file_id: u64,
    pub group_key: String,
    pub judul: String,
    #[default]
    pub versi: i32,
    #[default]
    pub akses: String,
    pub diarsipkan_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
