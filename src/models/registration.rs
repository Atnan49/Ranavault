use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Registration {
    pub id: u64,
    pub event_id: u64,
    pub category_id: u64,
    pub idempotency_key: String,
    pub nama: String,
    pub email: String,
    #[default]
    pub status: String,
    pub harga_saat_daftar: i32,
    pub kedaluwarsa_pada: Timestamp,
    pub bukti_diunggah_pada: Option<Timestamp>,
    pub kuota_dilepas_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
