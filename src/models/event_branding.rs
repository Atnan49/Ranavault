use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct EventBranding {
    pub id: u64,
    pub event_id: u64,
    pub template_slug: String,
    pub nama_penyelenggara: Option<String>,
    #[default]
    pub warna_utama: String,
    #[default]
    pub font_pasangan: String,
    pub logo_media_id: Option<u64>,
    pub poster_media_id: Option<u64>,
    #[default]
    pub istilah_json: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
