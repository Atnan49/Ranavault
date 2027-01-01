use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Category {
    pub id: u64,
    pub event_id: u64,
    pub nama: String,
    pub harga: i32,
    pub kuota: i32,
    #[default]
    pub terisi: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
