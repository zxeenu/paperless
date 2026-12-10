use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage;

use crate::models::{Document, DocumentKind};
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
        let stale = Document::query()
            .filter(
                Document::kind.is_in([DocumentKind::Document, DocumentKind::Signature, DocumentKind::Logo])
                    & Document::upload_ended.is_null()
                    & Document::deleted_at.is_null()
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

        Ok(())
    }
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
