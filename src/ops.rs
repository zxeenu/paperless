//! How the platform is doing, told to the ops group on Telegram: a daily heartbeat, and alerts as
//! problems happen.

use laravel::cache;
use laravel::db::{self, col};
use laravel::prelude::*;

use crate::config::telegram::Ops;
use crate::models::{Document, DocumentKind, DocumentWorkflow, WorkflowStatus};
use crate::telegram::{self, OpsTopic, escape};

/// A job ready this long without a worker taking it means the queue is stuck or behind.
pub const BACKLOG_AFTER_MINUTES: i64 = 10;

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

    let uploads = Document::query()
        .filter(Document::kind.eq(DocumentKind::Document) & Document::upload_ended.ge(since.clone()))
        .count()
        .await?;
    let signed = DocumentWorkflow::query()
        .filter(
            DocumentWorkflow::status.eq(WorkflowStatus::Approved) & DocumentWorkflow::completed_at.ge(since.clone()),
        )
        .count()
        .await?;
    let abandoned = Document::query()
        .filter(
            Document::upload_ended.is_null()
                & Document::deleted_at.ge(since.clone())
                & Document::kind.is_in([DocumentKind::Document, DocumentKind::Signature]),
        )
        .count()
        .await?;
    let waiting = db::table("jobs").filter(col("reserved_at").is_null()).count().await?;
    let failed = db::table("failed_jobs")
        .filter(col("failed_at").ge(since))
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
    if abandoned > 0 {
        lines.push(format!("Stalled uploads given up on: {abandoned}"));
    }

    Ok(lines.join("\n"))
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

    Ok(())
}

/// Sends an alert unless the same one went out within the last hour.
async fn alert(key: &str, html: &str) -> laravel::Result<()> {
    if cache::add(&format!("ops:alert:{key}"), true, ALERT_EVERY_MINUTES.minutes()).await? {
        telegram::post_to_ops(OpsTopic::Alerts, html).await?;
    }

    Ok(())
}
