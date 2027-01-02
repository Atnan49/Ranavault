use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct Category {
    pub id: u64,
    pub event_id: u64,
    pub nama: String,
    pub slug: Option<String>,
    #[default]
    pub jenis: String,
    #[default]
    pub anggota_min: i32,
    #[default]
    pub anggota_maks: i32,
    pub deskripsi: Option<String>,
    pub harga: i32,
    pub kuota: i32,
    #[default]
    pub terisi: i32,
    pub buka_pada: Option<Timestamp>,
    pub tutup_pada: Option<Timestamp>,
    pub tenggat_karya: Option<Timestamp>,
    pub bobot_penilaian: Option<Value>,
    pub image_media_id: Option<u64>,
    pub tautan_grup_wa: Option<String>,
    pub diarsipkan_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
