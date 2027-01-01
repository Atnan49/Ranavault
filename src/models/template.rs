use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct Template {
    pub id: u64,
    pub slug: String,
    pub nama: String,
    pub jenis: String,
    #[default]
    pub config_json: Value,
    #[default]
    pub versi: i32,
    #[default]
    pub harga: i32,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
