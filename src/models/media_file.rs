use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct MediaFile {
    pub id: u64,
    pub organization_id: u64,
    pub public_token: String,
    pub path: String,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    #[default]
    pub is_public: bool,
    pub created_at: Timestamp,
}
