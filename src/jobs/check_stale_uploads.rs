use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage;

use crate::jobs::ScanUpload;
use crate::models::{Document, DocumentKind, ScanStatus};
use crate::uploads;

/// How long an upload may go unfinished before it's checked.
pub const STALE_AFTER_MINUTES: i64 = 5;

/// How many checks may find the file missing before the upload is given up on.
pub const MAX_UPLOAD_CHECKS: i32 = 3;

/// Uploads looked at per run; the rest wait for the next one.
const BATCH: u64 = 100;

/// Catches uploads whose storage webhook never came. A file that's in storage is checked and
/// completed as the webhook would have; one that isn't is looked for again on the next run, and
/// after [`MAX_UPLOAD_CHECKS`] misses the upload is removed and the uploader told why.
#[derive(Queueable)]
pub struct CheckStaleUploads;

#[job]
impl CheckStaleUploads {
    pub async fn handle(self) -> laravel::Result<()> {
        // Looks for stalled uploads in every organization.
        let stale = Document::unscoped()
            .filter(
                Document::kind.is_in([
                    DocumentKind::Document,
                    DocumentKind::Signature,
                    DocumentKind::Logo,
                    DocumentKind::PaymentSlip,
                ]) & Document::upload_ended.is_null()
                    & Document::deleted_at.is_null()
                    & Document::scan_status.eq(ScanStatus::NotScanned)
                    & Document::upload_started.lt(laravel::now().minus(STALE_AFTER_MINUTES.minutes())),
            )
            .order_by(Document::upload_started.asc())
            .limit(BATCH)
            .get()
            .await?;

        // One upload going wrong mustn't hold up the others; it's tried again next run.
        for document in stale {
            let document_id = document.id;
            if let Err(error) = check(document).await {
                tracing::warn!(%document_id, %error, "Couldn't check a stalled upload");
            }
        }

        rescan().await
    }
}

/// How long a scan may stay queued before it's queued again, in case the queue lost it.
pub const RESCAN_PENDING_AFTER_MINUTES: i64 = 30;

/// How long after a failed scan it's tried again.
pub const RESCAN_FAILED_AFTER_MINUTES: i64 = 30;

/// Queues scans again: ones queued long ago that never answered, and failed ones, so uploads
/// become available once the scanner is back.
async fn rescan() -> laravel::Result<()> {
    // Looks for uploads waiting on the scanner in every organization.
    let waiting = Document::unscoped()
        .filter(
            Document::deleted_at.is_null()
                & ((Document::scan_status.eq(ScanStatus::Pending)
                    & Document::updated_at.lt(laravel::now().minus(RESCAN_PENDING_AFTER_MINUTES.minutes())))
                    | (Document::scan_status.eq(ScanStatus::Failed)
                        & Document::scanned_at.lt(laravel::now().minus(RESCAN_FAILED_AFTER_MINUTES.minutes())))),
        )
        .order_by(Document::updated_at.asc())
        .limit(BATCH)
        .get()
        .await?;

    for document in waiting {
        // Marked pending again first, which also restarts its wait, so it's queued once a round.
        if document.versioned_update().scan_status(ScanStatus::Pending).await? > 0 {
            ScanUpload {
                document_id: document.id,
            }
            .dispatch()
            .await?;
        }
    }

    Ok(())
}

async fn check(document: Document) -> laravel::Result<()> {
    if storage::exists(&document.storage_key).await? {
        return uploads::finish(document).await;
    }

    let attempts = document.upload_check_attempts + 1;
    if attempts >= MAX_UPLOAD_CHECKS {
        return uploads::abandon(document).await;
    }

    // A rename landing in between makes this miss; the next run counts it instead.
    document.versioned_update().upload_check_attempts(attempts).await?;

    Ok(())
}
