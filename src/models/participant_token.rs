use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ParticipantToken {
    pub id: u64,
    pub event_id: u64,
    pub participant_id: u64,
    pub jenis: String,
    pub token_hash: String,
    pub kedaluwarsa_pada: Timestamp,
    pub digunakan_pada: Option<Timestamp>,
    pub created_at: Timestamp,
}
