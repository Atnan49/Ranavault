use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct RegistrationAnswer {
    pub id: u64,
    pub registration_id: u64,
    pub form_field_id: u64,
    pub nilai_teks: Option<String>,
    pub nilai_json: Option<Value>,
    pub berkas_path: Option<String>,
    pub berkas_nama_asli: Option<String>,
    pub berkas_mime: Option<String>,
    pub berkas_ukuran: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
