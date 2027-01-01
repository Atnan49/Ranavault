pub mod backup;
mod inspire;
mod tahap1;

use laravel::schedule::{self, Schedule};

use crate::jobs::ReleaseExpiredRegistrations;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .job(ReleaseExpiredRegistrations)
        .every_minute()
        .without_overlapping()
        .on_one_runner();
}
