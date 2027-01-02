pub mod backup;
mod inspire;
mod tahap1;

use laravel::schedule::{self, Schedule};

use crate::jobs::{ReconcileOrders, ReleaseExpiredRegistrations};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .job(ReleaseExpiredRegistrations)
        .every_minute()
        .without_overlapping()
        .on_one_runner();
    schedule
        .job(ReconcileOrders)
        .every_ten_minutes()
        .without_overlapping()
        .on_one_runner();
}
