use laravel::queue::{Queueable, job};

use crate::models::Document;
use crate::telegram::escape;
use crate::{ops, uploads};

/// Finishes an upload storage has told us arrived: checks the file and completes the document,
/// or refuses it. Queued by storage's webhook, so a slow or failing storage read is retried here
/// instead of failing the webhook, which storage would keep sending. A repeated event does
/// nothing, since [`uploads::finish`] skips settled uploads.
#[derive(Queueable)]
pub struct FinishUpload {
    pub key: String,
}

#[job(tries = 4, backoff = [10.seconds(), 1.minutes(), 5.minutes()], timeout = 2.minutes())]
impl FinishUpload {
    pub async fn handle(self) -> laravel::Result<()> {
        // Storage's webhook knows only the file's key; finishing checks the key is in its organization's folder.
        let Some(document) = Document::unscoped()
            .filter(Document::storage_key.eq(&self.key))
            .first()
            .await?
        else {
            tracing::info!(key = self.key, "No document for the uploaded file");
            return Ok(());
        };

        uploads::finish(document).await
    }

    /// `CheckStaleUploads` still settles the upload; ops hear why it didn't finish sooner.
    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        tracing::error!(key = self.key, %error, "Couldn't finish an upload");

        ops::alert(
            &format!("finish-upload-failed:{}", self.key),
            &format!(
                "🚨 <b>An upload couldn't be finished</b>\n<code>{}</code>\n<code>{}</code>\nThe stale-upload check tries it again.",
                escape(&self.key),
                escape(&error.to_string().chars().take(1000).collect::<String>())
            ),
        )
        .await
    }
}
