use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct EventBrandingRevision {
    pub id: u64,
    pub event_id: u64,
    pub versi: i32,
    #[default]
    pub snapshot_json: Value,
    pub created_by_user_id: Option<u64>,
    pub created_at: Timestamp,
}
