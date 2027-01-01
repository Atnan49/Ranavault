use laravel::queue::{Queueable, job};

use crate::actions::expirations::release_expired_registrations;

#[derive(Queueable)]
pub struct ReleaseExpiredRegistrations;

#[job]
impl ReleaseExpiredRegistrations {
    pub async fn handle(self) -> laravel::Result<()> {
        let released = release_expired_registrations(laravel::now().into()).await?;
        tracing::info!(released, "Released expired unpaid registrations");

        Ok(())
    }
}
