mod demo_users;
mod dev_certs;
mod dev_workflow_races;
mod features;
mod inspire;
mod mail_test;
mod maintenance;
mod make_model;
mod ops_test;
mod organization_create;
mod platform_admin;
mod settings_set;
mod setup;
mod setup_fresh;
mod store_defaults;
mod telegram_setup;
use laravel::schedule::{self, Schedule};

use crate::jobs::{CheckStaleUploads, SendHeartbeat};
use crate::ops;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.job(CheckStaleUploads).every_five_minutes().on_one_runner();

    schedule
        .call(ops::check_health)
        .name("ops-check-health")
        .every_five_minutes()
        .on_one_runner();

    // Before the heartbeat, so the morning's alerts arrive together.
    schedule
        .command("storage:audit --alert")
        .daily_at("03:00")
        .on_one_runner();
    schedule
        .command("signing:check --alert")
        .daily_at("03:30")
        .on_one_runner();

    schedule
        .job(SendHeartbeat)
        .hourly()
        .when(ops::is_heartbeat_hour)
        .on_one_runner();
}
