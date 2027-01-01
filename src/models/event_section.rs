use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct EventSection {
    pub id: u64,
    pub event_id: u64,
    pub jenis: String,
    #[default]
    pub isi_json: Value,
    #[default]
    pub urutan: i32,
    #[default]
    pub tampil: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
