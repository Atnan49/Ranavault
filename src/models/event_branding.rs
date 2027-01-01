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
    #[default]
    pub gaya_linimasa: String,
    #[default]
    pub section_styles_json: Value,
    #[default]
    pub decorations_json: Value,
    #[default]
    pub section_order_json: Value,
    pub draft_json: Option<Value>,
    #[default]
    pub active_revision: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
