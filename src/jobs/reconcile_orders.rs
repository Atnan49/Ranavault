use laravel::queue::{Queueable, job};

use crate::actions::orders::sinkronkan_tertunda;

#[derive(Queueable)]
pub struct ReconcileOrders;

#[job]
impl ReconcileOrders {
    pub async fn handle(self) -> laravel::Result<()> {
        sinkronkan_tertunda().await
    }
}
