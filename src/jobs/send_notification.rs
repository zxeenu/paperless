use laravel::db::sqlx::types::uuid;
use laravel::mail;
use laravel::queue::{Queueable, job};

use crate::models::{DynamicTenantConfig, NotificationChannel, NotificationDelivery, SkipReason, TelegramAccount};
use crate::notifications::outbox::{self, Failure};
use crate::notifications::{self, NotificationEmail};
use crate::telegram;

/// Sends one email or Telegram delivery from the outbox and records how it went. Queued by
/// [`outbox::relay`] with the claim it holds; a job whose claim was taken over, or whose
/// delivery was sent already, does nothing. Errors sending are recorded on the delivery and
/// retried by the relay, not by the queue.
#[derive(Queueable)]
pub struct SendNotification {
    pub delivery_id: uuid::Uuid,
    pub claim_id: uuid::Uuid,
}

#[job(timeout = 2.minutes())]
impl SendNotification {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(delivery) = outbox::take(self.delivery_id, self.claim_id).await? else {
            return Ok(());
        };

        let outcome = send(&delivery).await;
        outbox::settle(&delivery, outcome).await
    }
}

async fn send(delivery: &NotificationDelivery) -> Result<(), Failure> {
    let tenant = &*delivery.tenant;
    let user = &*delivery.user;
    let url = notifications::url_for(tenant, delivery.path.as_deref());
    let language = DynamicTenantConfig::notification_language(tenant.id)
        .await
        .map_err(|error| Failure::Retry(error.to_string()))?;

    match delivery.channel {
        NotificationChannel::Email => mail::to(user)
            .send(NotificationEmail {
                language: language.clone(),
                subject: delivery.title.clone(),
                body: delivery.body.clone(),
                url,
                organization: tenant.name.clone(),
            })
            .await
            .map(|_| ())
            .map_err(|error| Failure::Retry(error.to_string())),
        NotificationChannel::Telegram => {
            if let Some(reason) = notifications::telegram_unavailable(tenant)
                .await
                .map_err(|error| Failure::Retry(error.to_string()))?
            {
                return Err(Failure::Skipped(reason));
            }
            let chat_id = TelegramAccount::for_user(user.id)
                .await
                .map_err(|error| Failure::Retry(error.to_string()))?
                .filter(|account| account.verified_at.is_some())
                .and_then(|account| account.chat_id)
                .ok_or(Failure::Skipped(SkipReason::NotConnected))?;

            telegram::send_message(
                &chat_id.to_string(),
                None,
                &notifications::telegram_message(tenant, &language, &delivery.title, &delivery.body, url.as_deref()),
            )
            .await
            .map_err(|error| Failure::Retry(error.to_string()))
        }
        NotificationChannel::InApp => Ok(()),
    }
}
