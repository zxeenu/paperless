mod bootstrap_dev;
mod inspire;
mod make_model;
mod setup;
mod store_defaults;
use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
