use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct OrganizationInvitation {
    pub id: u64,
    pub organization_id: u64,
    pub email: String,
    pub peran: String,
    pub token_hash: String,
    pub invited_by_user_id: u64,
    pub expires_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
