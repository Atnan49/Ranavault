use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct TeamMember {
    pub id: u64,
    pub team_id: u64,
    pub nama: String,
    pub email: String,
    pub whatsapp: String,
    pub peran: String,
    #[default]
    pub urutan: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
