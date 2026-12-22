use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{NotificationChannel, NotificationType, SettingLevel, Tenant, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    /// Email or Telegram waiting in the outbox, to be sent or tried again
    /// ([`crate::notifications::outbox`]).
    Pending,
    /// Put in the inbox, or accepted by the mailer or Telegram.
    Sent,
    /// Not sent: `skip_reason` says why.
    Skipped,
    /// Couldn't be sent: retries ran out, or it can't be sent at all. `last_error` says why.
    Failed,
}

/// Why a delivery was skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// A notification setting turned it off; `skipped_by` says whose.
    Setting,
    /// Platform admins turned Telegram off.
    TelegramOff,
    /// The organization doesn't send notifications to Telegram.
    NotOptedIn,
    /// The person hasn't connected Telegram, or disconnected it.
    NotConnected,
    /// The person isn't a member of the organization it's about, such as after being removed.
    NotMember,
}

/// One notification for one person on one channel: what it said, and whether it went out. Sent
/// in-app deliveries are the person's inbox; email and Telegram ones wait in the outbox as
/// `pending` until a [`crate::jobs::SendNotification`] sends them.
#[tenant_owned]
#[model]
pub struct NotificationDelivery {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub status: DeliveryStatus,
    pub skipped_by: Option<SettingLevel>,
    pub skip_reason: Option<SkipReason>,

    pub title: String,
    pub body: String,
    /// Where it leads in the organization, such as `/workflows/{id}/approvals`.
    pub path: Option<String>,
    /// The language the title and body are written in, which an email or Telegram message's
    /// own words follow.
    pub language: String,

    pub read_at: Option<Timestamp>,

    #[default]
    pub attempts: i32,
    pub last_error: Option<String>,
    pub next_attempt_at: Option<Timestamp>,
    /// Which queued job may send it, and until when.
    pub claim_id: Option<uuid::Uuid>,
    pub claimed_until: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl NotificationDelivery {
    /// The person's inbox in the organization: what was sent to them in the app.
    pub fn inbox(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::db::Builder<NotificationDelivery> {
        Self::received(tenant_id, user_id).filter(NotificationDelivery::channel.eq(NotificationChannel::InApp))
    }

    /// Everything sent to the person in the organization, on any channel.
    pub fn received(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::db::Builder<NotificationDelivery> {
        NotificationDelivery::scoped(tenant_id)
            .filter(NotificationDelivery::user_id.eq(user_id) & NotificationDelivery::status.eq(DeliveryStatus::Sent))
    }

    pub async fn unread_count(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<u64> {
        Self::inbox(tenant_id, user_id)
            .filter(NotificationDelivery::read_at.is_null())
            .count()
            .await
    }

    /// Puts a failed delivery back in the outbox with a full set of attempts, to be sent on the
    /// relay's next run. `false` when it isn't failed (any more).
    pub async fn retry(&self) -> laravel::Result<bool> {
        let now = laravel::now();
        let updated = NotificationDelivery::scoped(self.tenant_id)
            .filter(NotificationDelivery::id.eq(self.id) & NotificationDelivery::status.eq(DeliveryStatus::Failed))
            .update()
            .status(DeliveryStatus::Pending)
            .attempts(0)
            .last_error(None::<String>)
            .next_attempt_at(Some(now.timestamp()))
            .claim_id(None::<uuid::Uuid>)
            .claimed_until(None::<Timestamp>)
            .updated_at(now)
            .await?;

        Ok(updated == 1)
    }

    /// Marks the person's unread inbox notifications read, or only `id`.
    pub async fn mark_read(tenant_id: uuid::Uuid, user_id: uuid::Uuid, id: Option<uuid::Uuid>) -> laravel::Result<()> {
        Self::inbox(tenant_id, user_id)
            .filter(NotificationDelivery::read_at.is_null())
            .filter(id.map(|id| NotificationDelivery::id.eq(id)))
            .update()
            .read_at(Some(laravel::now()))
            .await?;

        Ok(())
    }
}
