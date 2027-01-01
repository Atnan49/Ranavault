use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Payment {
    pub id: u64,
    pub registration_id: u64,
    pub berkas_bukti: String,
    pub mime_type: String,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
