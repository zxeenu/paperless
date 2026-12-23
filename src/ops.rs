//! How the platform is doing, told to the ops group on Telegram: a daily heartbeat, and alerts as
//! problems happen.

use laravel::cache;
use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::tz;

use crate::config::security_headers::SecurityHeaders;
use crate::config::telegram::Ops;
use crate::models::{
    Backup, CspViolation, DeliveryStatus, Document, DocumentKind, DocumentWorkflow, DocumentWorkflowSigningAttempt,
    NotificationDelivery, WorkflowStatus,
};
use crate::telegram::{self, OpsTopic, escape};

/// A job ready this long without a worker taking it means the queue is stuck or behind.
pub const BACKLOG_AFTER_MINUTES: i64 = 10;

/// An approved workflow without a signed copy this long after approval, and no failure recorded,
/// was never attempted or is stuck: the event was lost, or no worker is running.
pub const SIGNED_COPY_AFTER_MINUTES: i64 = 15;

/// An email or Telegram notification still waiting this long after it was due means the relay or
/// the queue isn't running.
pub const NOTIFICATIONS_WAITING_AFTER_MINUTES: i64 = 15;

/// Backups run nightly, so none in this long means the backup container stopped or keeps failing.
pub const BACKUP_STALE_AFTER_HOURS: i64 = 26;

/// The same problem is reported at most once in this long.
const ALERT_EVERY_MINUTES: i64 = 60;

/// Whether it's now the ops timezone's heartbeat hour. The scheduler runs in UTC and asks hourly.
pub async fn is_heartbeat_hour() -> laravel::Result<bool> {
    let ops = laravel::config().section::<Ops>().clone();

    Ok(laravel::now().in_tz(&ops.timezone)?.hour() == ops.heartbeat_hour)
}

/// The daily summary for the heartbeat topic: that the platform is up, and the last day's work.
pub async fn heartbeat() -> laravel::Result<String> {
    let since = laravel::now().minus(1.days());

    // Counts for the platform across every organization.
    let uploads = Document::unscoped()
        .filter(Document::kind.eq(DocumentKind::Document) & Document::upload_ended.ge(since.clone()))
        .count()
        .await?;
    let signed = DocumentWorkflow::unscoped()
        .filter(
            DocumentWorkflow::status.eq(WorkflowStatus::Approved) & DocumentWorkflow::completed_at.ge(since.clone()),
        )
        .count()
        .await?;
    let abandoned = Document::unscoped()
        .filter(
            Document::upload_ended.is_null()
                & Document::deleted_at.ge(since.clone())
                & Document::kind.is_in([DocumentKind::Document, DocumentKind::Signature]),
        )
        .count()
        .await?;
    let csp_kinds = CspViolation::query()
        .filter(CspViolation::last_seen_at.ge(since.clone()))
        .count()
        .await?;
    let waiting = db::table("jobs").filter(col("reserved_at").is_null()).count().await?;
    let failed = db::table("failed_jobs")
        .filter(col("failed_at").ge(since.clone()))
        .count()
        .await?;

    let version = laravel::config().section::<Ops>().version.clone();
    let mut lines = vec![format!(
        "✅ <b>Up</b>{}",
        version
            .map(|version| format!(" · <code>{}</code>", escape(&version)))
            .unwrap_or_default(),
    )];
    lines.push(format!("Last 24h: {uploads} uploads, {signed} workflows signed"));
    lines.push(format!("Queue: {waiting} waiting · {failed} failed"));
    let unsent = NotificationDelivery::unscoped()
        .filter(NotificationDelivery::status.eq(DeliveryStatus::Pending))
        .count()
        .await?;
    let undelivered = NotificationDelivery::unscoped()
        .filter(NotificationDelivery::status.eq(DeliveryStatus::Failed) & NotificationDelivery::updated_at.ge(since))
        .count()
        .await?;
    lines.push(format!(
        "Notifications: {unsent} waiting · {undelivered} failed in the last 24h"
    ));
    lines.push(server_time());
    lines.push(last_backup().await?);
    if abandoned > 0 {
        lines.push(format!("Stalled uploads given up on: {abandoned}"));
    }
    if csp_kinds > 0 {
        lines.push(format!(
            "Content-Security-Policy violations reported: {csp_kinds} kind(s)"
        ));
    }

    Ok(lines.join("\n"))
}

/// The server's clock and timezone, so a wrong clock or an unexpected timezone shows. The app
/// itself keeps time in UTC whatever the server's timezone is.
fn server_time() -> String {
    let timezone = tz::TimeZone::system();
    let name = timezone.iana_name().unwrap_or("unknown").to_string();
    let local = laravel::now().with_time_zone(timezone);

    format!(
        "Server time: <code>{}</code> · timezone <code>{}</code>",
        local.strftime("%Y-%m-%d %H:%M:%S %:z"),
        escape(&name)
    )
}

/// When the last backup finished, how big it was and its snapshot, warning when it's stale.
async fn last_backup() -> laravel::Result<String> {
    let Some(backup) = Backup::latest().await? else {
        return Ok("Backups: none recorded".to_string());
    };
    let hours = hours_since(&backup.finished_at);
    let warning = if hours >= BACKUP_STALE_AFTER_HOURS {
        "⚠️ "
    } else {
        ""
    };

    Ok(format!(
        "{warning}Last backup: {} ago · {} · <code>{}</code>",
        age(hours),
        size(backup.size_bytes),
        escape(&backup.snapshot_id)
    ))
}

fn hours_since(moment: &laravel::time::Timestamp) -> i64 {
    (laravel::now().timestamp().as_second() - moment.as_second()) / 3600
}

fn age(hours: i64) -> String {
    match hours {
        0 => "under an hour".to_string(),
        1..48 => format!("{hours}h"),
        _ => format!("{} days", hours / 24),
    }
}

fn size(bytes: i64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = "bytes";
    for next in UNITS {
        if value < 1000.0 {
            break;
        }
        value /= 1000.0;
        unit = next;
    }
    if unit == "bytes" {
        format!("{bytes} bytes")
    } else {
        format!("{value:.1} {unit}")
    }
}

/// Looks for problems and alerts the ops group about each. Runs in the scheduler itself rather
/// than on the queue, so a stuck queue can't hide its own backlog.
pub async fn check_health() -> laravel::Result<()> {
    let now = laravel::now();

    let failed = db::table("failed_jobs")
        .filter(col("failed_at").ge(now.minus(ALERT_EVERY_MINUTES.minutes())))
        .count()
        .await?;
    if failed > 0 {
        alert(
            "failed-jobs",
            &format!("🚨 <b>{failed} job(s) failed</b> in the last hour. See <code>queue:failed</code> on the server."),
        )
        .await?;
    }

    let backlog = db::table("jobs")
        .filter(col("reserved_at").is_null() & col("available_at").lt(now.minus(BACKLOG_AFTER_MINUTES.minutes())))
        .count()
        .await?;
    if backlog > 0 {
        alert(
            "queue-backlog",
            &format!(
                "🚨 <b>The queue is stuck:</b> {backlog} job(s) have waited over {BACKLOG_AFTER_MINUTES} minutes. Is the queue worker running?"
            ),
        )
        .await?;
    }

    let unsigned = missing_signed_copies()
        .await?
        .iter()
        .filter(|copy| !copy.gave_up)
        .count();
    if unsigned > 0 {
        alert(
            "signed-copies-missing",
            &format!(
                "🚨 <b>{unsigned} approved workflow(s) have no signed copy</b> after {SIGNED_COPY_AFTER_MINUTES} minutes, and no attempt failed. Is the queue worker running? Each can be retried from its approvals page."
            ),
        )
        .await?;
    }

    alert_notifications().await?;

    if let Some(backup) = Backup::latest().await? {
        let hours = hours_since(&backup.finished_at);
        if hours >= BACKUP_STALE_AFTER_HOURS {
            alert(
                "backup-stale",
                &format!(
                    "🚨 <b>No backup for {}</b>. Is the backup container running? See <code>docker compose logs backup</code> on the server.",
                    age(hours)
                ),
            )
            .await?;
        }
    }

    alert_new_csp_violations().await
}

/// Email and Telegram notifications that failed in the last hour, and any left waiting long after
/// they were due.
async fn alert_notifications() -> laravel::Result<()> {
    let now = laravel::now();

    // Alerts ops about deliveries in every organization.
    let failed = NotificationDelivery::unscoped()
        .filter(
            NotificationDelivery::status.eq(DeliveryStatus::Failed)
                & NotificationDelivery::updated_at.ge(now.minus(ALERT_EVERY_MINUTES.minutes())),
        )
        .count()
        .await?;
    if failed > 0 {
        alert(
            "notifications-failed",
            &format!(
                "🚨 <b>{failed} notification(s) couldn't be sent</b> in the last hour, and won't be tried again. Each one's error is on the Notifications pages."
            ),
        )
        .await?;
    }

    let waiting = NotificationDelivery::unscoped()
        .filter(
            NotificationDelivery::status.eq(DeliveryStatus::Pending)
                & NotificationDelivery::next_attempt_at
                    .lt(now.minus(NOTIFICATIONS_WAITING_AFTER_MINUTES.minutes()).timestamp()),
        )
        .count()
        .await?;
    if waiting > 0 {
        alert(
            "notifications-waiting",
            &format!(
                "🚨 <b>{waiting} notification(s) are waiting to be sent</b>, over {NOTIFICATIONS_WAITING_AFTER_MINUTES} minutes after they were due. Are the scheduler and the queue worker running?"
            ),
        )
        .await?;
    }

    Ok(())
}

/// The kinds of Content-Security-Policy violation first reported in the last hour, so a page the
/// policy breaks (or an injected script) is noticed while the policy is still report-only.
async fn alert_new_csp_violations() -> laravel::Result<()> {
    let since = laravel::now().minus(ALERT_EVERY_MINUTES.minutes());
    let new = CspViolation::query()
        .filter(CspViolation::first_seen_at.ge(since))
        .order_by(CspViolation::first_seen_at.asc())
        .get()
        .await?;
    if new.is_empty() {
        return Ok(());
    }

    let mode = laravel::config().section::<SecurityHeaders>().csp_mode.clone();
    let mut lines = vec![format!(
        "🛡️ <b>{} new Content-Security-Policy violation(s)</b> (<code>CSP_MODE={}</code>)",
        new.len(),
        escape(&mode)
    )];
    for violation in new.iter().take(5) {
        lines.push(format!(
            "<code>{}</code> blocked <code>{}</code> on <code>{}</code>{}",
            escape(&violation.directive),
            escape(&violation.blocked),
            escape(&violation.page),
            violation
                .source
                .as_deref()
                .map(|source| format!(" from <code>{}</code>", escape(source)))
                .unwrap_or_default(),
        ));
    }
    if new.len() > 5 {
        lines.push(format!("…and {} more.", new.len() - 5));
    }
    lines.push("All of them are in the <code>csp_violations</code> table.".to_string());

    alert("csp-violations", &lines.join("\n")).await
}

/// An approved workflow without its signed copy, and whether making it was given up on.
pub struct MissingSignedCopy {
    pub workflow: DocumentWorkflow,
    pub gave_up: bool,
}

/// Approved workflows still without a signed copy [`SIGNED_COPY_AFTER_MINUTES`] after approval,
/// oldest first.
pub async fn missing_signed_copies() -> laravel::Result<Vec<MissingSignedCopy>> {
    // Looks for missing signed copies in every organization.
    let workflows = DocumentWorkflow::unscoped()
        .filter(
            DocumentWorkflow::status.eq(WorkflowStatus::Approved)
                & DocumentWorkflow::signed_document_id.is_null()
                & DocumentWorkflow::deleted_at.is_null()
                & DocumentWorkflow::completed_at.lt(laravel::now().minus(SIGNED_COPY_AFTER_MINUTES.minutes())),
        )
        .order_by(DocumentWorkflow::completed_at.asc())
        .get()
        .await?;

    let mut missing = Vec::with_capacity(workflows.len());
    for workflow in workflows {
        let gave_up = DocumentWorkflowSigningAttempt::gave_up_at(&workflow).await?.is_some();
        missing.push(MissingSignedCopy { workflow, gave_up });
    }

    Ok(missing)
}

/// Where alerts remember what they've sent: the database, or this process's memory while the
/// database can't be reached, so an outage still alerts, a few times rather than never.
pub fn alert_cache() -> laravel::Result<cache::Repository> {
    cache::store("failover")
}

/// Whether an alert with `key` would go out now, not having gone out within the last hour.
pub async fn alert_is_due(key: &str) -> laravel::Result<bool> {
    Ok(!alert_cache()?.has(&format!("ops:alert:{key}")).await?)
}

/// Sends an alert unless the same one went out within the last hour. The hour starts only once
/// the post goes through: the key is claimed first, so two checks running at once don't both
/// post, and let go if the post fails, so the next check tries again.
pub async fn alert(key: &str, html: &str) -> laravel::Result<()> {
    let key = format!("ops:alert:{key}");
    let sent = alert_cache()?;
    if !sent.add(&key, true, ALERT_EVERY_MINUTES.minutes()).await? {
        return Ok(());
    }
    if let Err(error) = telegram::post_to_ops(OpsTopic::Alerts, html).await {
        sent.forget(&key).await?;
        return Err(error);
    }

    Ok(())
}
