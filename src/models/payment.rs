use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Payment {
    pub id: u64,
    pub registration_id: u64,
    pub berkas_bukti: String,
    pub mime_type: String,
    #[default]
    pub metode: String,
    #[default]
    pub jumlah: i32,
    pub diperiksa_oleh: Option<u64>,
    pub diperiksa_pada: Option<Timestamp>,
    pub alasan_tolak: Option<String>,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
