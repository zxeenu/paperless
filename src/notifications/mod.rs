//! Telling people about things that happened, on the channels the platform, their organization
//! and they themselves chose. See [`NotificationSettings`] for how those choices combine.
//!
//! Every notification for every person and channel is recorded as a [`NotificationDelivery`],
//! sent or skipped. In-app ones are the person's inbox, pushed to their open tabs as they arrive.
//! Email goes through the configured mailer, which only logs it until real email is set up.

pub mod mailpit;

use laravel::db::sqlx::types::uuid;
use laravel::mail::{self, Mailable};
use laravel::model::create;
use serde::Serialize;

use crate::events::notifications::InboxNotificationArrived;
use crate::http::cross_domain::url_on;
use crate::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationSettings, NotificationType, Tenant, User,
};

/// What to tell people: one of the [`NotificationType`]s, in words.
pub struct Notification {
    pub r#type: NotificationType,
    pub title: String,
    pub body: String,
    /// Where it leads in the organization, such as `/workflows/{id}/approvals`.
    pub path: Option<String>,
}

/// An inbox notification, as the bell and the inbox page show it.
#[derive(Clone, Serialize, schemars::JsonSchema)]
pub struct InboxItem {
    pub id: uuid::Uuid,
    /// The organization it's from: tabs open on another organization leave it alone.
    pub tenant_id: uuid::Uuid,
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub title: String,
    pub body: String,
    pub path: Option<String>,
    /// When it was read in the app. Always `None` for email.
    pub read_at: Option<String>,
    pub created_at: String,
}

impl From<&NotificationDelivery> for InboxItem {
    fn from(delivery: &NotificationDelivery) -> Self {
        InboxItem {
            id: delivery.id,
            tenant_id: delivery.tenant_id,
            r#type: delivery.r#type,
            channel: delivery.channel,
            title: delivery.title.clone(),
            body: delivery.body.clone(),
            path: delivery.path.clone(),
            read_at: delivery.read_at.as_ref().map(ToString::to_string),
            created_at: delivery.created_at.to_string(),
        }
    }
}

#[derive(Mailable)]
#[mail(subject = "{subject}", view = "mail.notification")]
pub struct NotificationEmail {
    pub subject: String,
    pub body: String,
    /// The notification's page, on the organization's domain.
    pub url: Option<String>,
    pub organization: String,
}

/// Sends `notification` to each of `user_ids` in the organization, on every channel their
/// settings allow, and records each delivery. Called inside a transaction, it all waits for the
/// commit: the records roll back with it, and broadcasts and queued email go out only after.
pub async fn notify(tenant_id: uuid::Uuid, user_ids: &[uuid::Uuid], notification: Notification) -> laravel::Result<()> {
    let mut user_ids = user_ids.to_vec();
    user_ids.sort();
    user_ids.dedup();

    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let users = User::query().filter(User::id.is_in(&user_ids)).get().await?;
    let settings = NotificationSettings::load(Some(tenant_id), &user_ids).await?;

    for user in &users {
        for &channel in notification.r#type.channels() {
            let resolved = settings.for_user(user.id, notification.r#type, channel);
            let delivery = create!(NotificationDelivery {
                tenant_id: tenant_id,
                user_id: user.id,
                r#type: notification.r#type,
                channel: channel,
                status: if resolved.enabled {
                    DeliveryStatus::Sent
                } else {
                    DeliveryStatus::Skipped
                },
                skipped_by: (!resolved.enabled).then_some(resolved.decided_by),
                title: notification.title.clone(),
                body: notification.body.clone(),
                path: notification.path.clone(),
            })
            .await?;

            if !resolved.enabled {
                continue;
            }

            match channel {
                NotificationChannel::InApp => {
                    InboxNotificationArrived {
                        user_id: user.id,
                        notification: InboxItem::from(&delivery),
                    }
                    .dispatch()
                    .await?;
                }
                NotificationChannel::Email => {
                    let url = notification
                        .path
                        .as_deref()
                        .map(|path| url_on(&laravel::config().app.url, &tenant.domain, path));

                    mail::to(user)
                        .queue(NotificationEmail {
                            subject: notification.title.clone(),
                            body: notification.body.clone(),
                            url,
                            organization: tenant.name.clone(),
                        })
                        .await?;
                }
            }
        }
    }

    Ok(())
}
