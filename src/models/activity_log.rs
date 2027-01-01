use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct ActivityLog {
    pub id: u64,
    pub organization_id: Option<u64>,
    pub actor_user_id: Option<u64>,
    pub aksi: String,
    pub objek_tipe: String,
    pub objek_id: Option<u64>,
    pub ringkasan: String,
    #[default]
    pub metadata: Value,
    pub created_at: Timestamp,
}
