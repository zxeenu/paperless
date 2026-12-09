use laravel::queue::{Queueable, job};

use crate::telegram;

/// Sends a notification to someone's Telegram chat. Queued, so it goes out only once the work
/// that caused it is committed.
#[derive(Queueable)]
pub struct SendTelegramNotification {
    pub chat_id: i64,
    pub html: String,
}

#[job]
impl SendTelegramNotification {
    pub async fn handle(self) -> laravel::Result<()> {
        telegram::send_message(&self.chat_id.to_string(), None, &self.html).await
    }
}
