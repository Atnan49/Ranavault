use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct FormField {
    pub id: u64,
    pub event_id: u64,
    pub label: String,
    pub jenis: String,
    #[default]
    pub wajib: bool,
    #[default]
    pub opsi_json: Value,
    #[default]
    pub urutan: i32,
    #[default]
    pub is_system: bool,
    pub diarsipkan_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
