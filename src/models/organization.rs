use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Organization {
    pub id: u64,
    pub nama: String,
    pub slug: String,
    pub info_pembayaran: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
