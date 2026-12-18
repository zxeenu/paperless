use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::storage;

use crate::config::clamav::ClamAv;
use crate::models::Document;

/// Files deleted per run; the rest wait for the next one.
const BATCH: u64 = 200;

/// Deletes infected files kept in quarantine longer than `QUARANTINE_RETENTION_DAYS`. Runs daily.
/// The document stays, deleted, as the record of what was found.
#[derive(Queueable)]
pub struct PurgeQuarantine;

#[job]
impl PurgeQuarantine {
    pub async fn handle(self) -> laravel::Result<()> {
        let days = laravel::config().section::<ClamAv>().quarantine_retention_days;
        // Purges quarantined files in every organization.
        let expired = Document::unscoped()
            .filter(
                Document::quarantined_at.lt(laravel::now().minus(days.days()))
                    & Document::quarantine_deleted_at.is_null(),
            )
            .order_by(Document::quarantined_at.asc())
            .limit(BATCH)
            .get()
            .await?;

        for document in expired {
            storage::delete(&document.quarantine_key()).await?;
            // In case moving it into quarantine failed.
            storage::delete(&document.storage_key).await?;
            // A missed write (the row changed meanwhile) is picked up next run; deleting again is
            // harmless.
            document
                .versioned_update()
                .quarantine_deleted_at(Some(laravel::now()))
                .await?;
            tracing::info!(document_id = %document.id, "Deleted a quarantined file");
        }

        Ok(())
    }
}
