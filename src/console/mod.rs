mod demo_users;
mod dev_certs;
mod dev_workflow_races;
mod features;
mod mail_test;
mod maintenance;
mod make_model;
mod ops_test;
mod organization_create;
mod organization_plan;
mod platform_admin;
mod seal;
mod settings_set;
mod setup;
mod setup_fresh;
mod signing_samples;
mod store_defaults;
mod telegram_setup;
mod two_factor_reset;
mod user_create;
use laravel::schedule::{self, Schedule};

/// Commands that drop data, refused in production even with `--force`: a live database is never
/// wiped. The framework only asks for confirmation, and `--force` skips that.
const REFUSED_IN_PRODUCTION: &[&str] = &["migrate:fresh"];

/// The command in `args` that production refuses, if there is one. Takes the configuration
/// because it runs before the application starts a command.
pub fn refused_in_production(config: &laravel::config::Config, args: &[String]) -> Option<&'static str> {
    if !config.app.env.is_production() {
        return None;
    }

    refused_command(args)
}

fn refused_command(args: &[String]) -> Option<&'static str> {
    REFUSED_IN_PRODUCTION
        .iter()
        .copied()
        .find(|command| args.iter().any(|arg| arg == command))
}

use crate::jobs::{CheckSeal, CheckStaleUploads, PurgeQuarantine, RenewTerms, SendHeartbeat, SendSignatureReminders};
use crate::notifications::outbox;
use crate::ops;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Email and Telegram wait in the outbox until this queues them.
    schedule
        .call(outbox::relay)
        .name("notifications-relay")
        .every_five_seconds()
        .on_one_runner();

    schedule.job(CheckStaleUploads).every_five_minutes().on_one_runner();
    schedule.job(SendSignatureReminders).every_minute().on_one_runner();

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
    schedule.job(CheckSeal).daily_at("03:45").on_one_runner();
    schedule.job(PurgeQuarantine).daily_at("04:00").on_one_runner();
    // Hourly, as terms end at the time of day they started.
    schedule.job(RenewTerms).hourly().on_one_runner();
    schedule.command("logs:drain").every_fifteen_minutes().on_one_runner();

    schedule
        .job(SendHeartbeat)
        .hourly()
        .when(ops::is_heartbeat_hour)
        .on_one_runner();
}

#[cfg(test)]
mod tests {
    use super::refused_command;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn wiping_the_database_is_refused_however_it_is_asked_for() {
        assert_eq!(refused_command(&args("app migrate:fresh")), Some("migrate:fresh"));
        assert_eq!(
            refused_command(&args("app migrate:fresh --force --seed")),
            Some("migrate:fresh")
        );
        assert_eq!(refused_command(&args("app migrate --force")), None);
        assert_eq!(refused_command(&args("app setup:fresh:prod admin@example.com")), None);
    }
}
