mod dev_certs;
mod dev_workflow_races;
mod inspire;
mod mail_test;
mod make_model;
mod platform_admin;
mod setup;
mod setup_dev;
mod setup_fresh;
mod store_defaults;
use laravel::schedule::{self, Schedule};

use crate::jobs::CheckStaleUploads;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.job(CheckStaleUploads).every_five_minutes().on_one_runner();
}
