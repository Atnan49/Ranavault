use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Event {
    pub id: u64,
    pub organization_id: u64,
    pub subdomain: String,
    pub judul: String,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Event {
    pub async fn find_published_by_subdomain(subdomain: &str) -> laravel::Result<Option<Self>> {
        let normalized = subdomain.trim().to_ascii_lowercase();

        Self::first_where(Self::subdomain.eq(&normalized) & Self::status.eq("terbit")).await
    }
}
