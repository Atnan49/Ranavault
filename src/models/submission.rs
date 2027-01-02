use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Submission {
    pub id: u64,
    pub registration_id: u64,
    pub event_id: u64,
    pub category_id: u64,
    pub judul: String,
    pub deskripsi: Option<String>,
    pub tautan_eksternal: Option<String>,
    pub berkas_path: Option<String>,
    pub berkas_nama_asli: Option<String>,
    pub berkas_mime: Option<String>,
    pub berkas_ukuran: Option<i64>,
    pub dikumpulkan_pada: Option<Timestamp>,
    pub dikunci_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
