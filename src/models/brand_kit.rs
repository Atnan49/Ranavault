use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct BrandKit {
    pub id: u64,
    pub organization_id: u64,
    pub nama_penyelenggara: Option<String>,
    #[default]
    pub warna_utama: String,
    #[default]
    pub font_pasangan: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
