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
    /// Put in the inbox, or handed to the mailer (which only logs it until email is set up).
    Sent,
    /// A setting turned it off; `skipped_by` says whose.
    Skipped,
}

/// One notification for one person on one channel: what it said, and whether it went out. Sent
/// in-app deliveries are the person's inbox.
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

    pub title: String,
    pub body: String,
    /// Where it leads in the organization, such as `/workflows/{id}/approvals`.
    pub path: Option<String>,

    pub read_at: Option<Timestamp>,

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
        NotificationDelivery::query().filter(
            NotificationDelivery::tenant_id.eq(tenant_id)
                & NotificationDelivery::user_id.eq(user_id)
                & NotificationDelivery::status.eq(DeliveryStatus::Sent),
        )
    }

    pub async fn unread_count(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<u64> {
        Self::inbox(tenant_id, user_id)
            .filter(NotificationDelivery::read_at.is_null())
            .count()
            .await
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
