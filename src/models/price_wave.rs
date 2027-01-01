use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PriceWave {
    pub id: u64,
    pub category_id: u64,
    pub nama: String,
    pub harga: i32,
    pub mulai_pada: Timestamp,
    pub berakhir_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
