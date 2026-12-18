use laravel::db::sqlx::types::uuid;
use laravel::queue::{Queueable, job};

use crate::malware::Scanner;
use crate::models::Document;
use crate::telegram::escape;
use crate::{ops, uploads};

/// Scans an upload that passed its checks for malware, then completes it, or quarantines it if
/// it's infected. Retried while the scanner can't answer; after the last try the upload is marked
/// `failed`, still hidden, and [`crate::jobs::CheckStaleUploads`] queues it again later.
#[derive(Queueable)]
pub struct ScanUpload {
    pub document_id: uuid::Uuid,
}

#[job(tries = 4, backoff = [30.seconds(), 2.minutes(), 10.minutes()], timeout = 3.minutes())]
impl ScanUpload {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(document) = waiting(self.document_id).await? else {
            return Ok(());
        };

        let scan = laravel::resolve::<Scanner>().await?.scan(&document.storage_key).await?;
        uploads::finish_scan(document, scan).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(document_id = %self.document_id, %error, "Couldn't scan an upload for malware");
        let Some(document) = waiting(self.document_id).await? else {
            return Ok(());
        };

        uploads::scan_failed(document, &error.to_string()).await?;
        ops::alert(
            "scan-upload-failed",
            &format!(
                "🚨 <b>Uploads can't be checked for malware</b>\n<code>{}</code>\nThey stay unavailable and are tried again every half hour.",
                escape(&error.to_string().chars().take(1000).collect::<String>())
            ),
        )
        .await
    }
}

/// The document, if it still waits for a scan.
async fn waiting(document_id: uuid::Uuid) -> laravel::Result<Option<Document>> {
    // The job carries only the document's id.
    Ok(Document::unscoped()
        .find(document_id)
        .await?
        .filter(|document| document.deleted_at.is_none() && document.scan_status.awaits_scan()))
}
