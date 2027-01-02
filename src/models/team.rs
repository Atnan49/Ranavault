use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Team {
    pub id: u64,
    pub registration_id: u64,
    pub event_id: u64,
    pub nama_tim: String,
    pub asal_instansi: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
