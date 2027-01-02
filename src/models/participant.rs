use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Participant {
    pub id: u64,
    pub event_id: u64,
    pub email: String,
    pub nama: String,
    pub whatsapp: Option<String>,
    pub asal_instansi: Option<String>,
    pub password_hash: Option<String>,
    pub email_terverifikasi_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
