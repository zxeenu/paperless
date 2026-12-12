//! Telling people about things that happened, on the channels the platform, their organization
//! and they themselves chose. See [`NotificationSettings`] for how those choices combine.
//!
//! Every notification for every person and channel is recorded as a [`NotificationDelivery`].
//! In-app ones are the person's inbox, sent once committed and pushed to their open tabs. Email
//! and Telegram (for people who connected it, in organizations that opted in) wait in the
//! [`outbox`] until a job sends them. One that a setting turned off, or that can't reach the
//! person (Telegram off, or not connected), is recorded as skipped with the reason.

pub mod mailpit;
pub mod outbox;

use laravel::db::sqlx::types::uuid;
use laravel::feature::{self, HasFeatures as _};
use laravel::mail::Mailable;
use laravel::model::create;
use serde::Serialize;

use crate::events::notifications::InboxNotificationArrived;
use crate::features;
use crate::http::cross_domain::url_on;
use crate::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationSettings, NotificationType, SkipReason,
    TelegramAccount, Tenant, User,
};
use crate::telegram::escape;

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

/// The channels notifications can use for `tenant`, or across the platform without one. Telegram
/// needs the platform's `telegram` switch on and, in an organization, its own
/// `telegram_notifications`.
pub async fn available_channels(tenant: Option<&Tenant>) -> laravel::Result<Vec<NotificationChannel>> {
    let telegram = feature::active(features::telegram).await?
        && match tenant {
            Some(tenant) => tenant.features().active(features::telegram_notifications).await?,
            None => true,
        };

    Ok(NotificationChannel::ALL
        .into_iter()
        .filter(|channel| *channel != NotificationChannel::Telegram || telegram)
        .collect())
}

/// Sends `notification` to each of `user_ids` in the organization, on every channel their
/// settings allow, and records each delivery. Called inside a transaction, it all waits for the
/// commit: the records roll back with it, inbox broadcasts go out only after, and the outbox
/// sends email and Telegram once the relay finds them committed.
pub async fn notify(tenant_id: uuid::Uuid, user_ids: &[uuid::Uuid], notification: Notification) -> laravel::Result<()> {
    let mut user_ids = user_ids.to_vec();
    user_ids.sort();
    user_ids.dedup();

    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let users = User::query().filter(User::id.is_in(&user_ids)).get().await?;
    let settings = NotificationSettings::load(Some(tenant_id), &user_ids).await?;
    let telegram_off = telegram_unavailable(&tenant).await?;
    let on_telegram: Vec<uuid::Uuid> = if telegram_off.is_none() {
        connected_to_telegram(&user_ids).await?
    } else {
        Vec::new()
    };

    for user in &users {
        // Telegram is skipped, and says why, for people it can't reach.
        let unreachable = |channel: NotificationChannel| match channel {
            NotificationChannel::Telegram => {
                telegram_off.or((!on_telegram.contains(&user.id)).then_some(SkipReason::NotConnected))
            }
            _ => None,
        };

        for &channel in notification.r#type.channels() {
            let resolved = settings.for_user(user.id, notification.r#type, channel);
            let skip_reason = unreachable(channel).or((!resolved.enabled).then_some(SkipReason::Setting));
            let now = laravel::now();
            let status = match (skip_reason, channel) {
                (Some(_), _) => DeliveryStatus::Skipped,
                (None, NotificationChannel::InApp) => DeliveryStatus::Sent,
                (None, _) => DeliveryStatus::Pending,
            };
            let delivery = create!(NotificationDelivery {
                tenant_id: tenant_id,
                user_id: user.id,
                r#type: notification.r#type,
                channel: channel,
                status: status,
                skipped_by: (skip_reason == Some(SkipReason::Setting)).then_some(resolved.decided_by),
                skip_reason: skip_reason,
                title: notification.title.clone(),
                body: notification.body.clone(),
                path: notification.path.clone(),
                next_attempt_at: (status == DeliveryStatus::Pending).then(|| now.clone()),
                sent_at: (status == DeliveryStatus::Sent).then_some(now),
            })
            .await?;

            if status == DeliveryStatus::Sent {
                announce(user.id, InboxItem::from(&delivery)).await?;
            }
        }
    }

    Ok(())
}

/// Why Telegram can't be used in `tenant` at all, if it can't: switched off on the platform, or
/// the organization doesn't send there.
pub async fn telegram_unavailable(tenant: &Tenant) -> laravel::Result<Option<SkipReason>> {
    if !feature::active(features::telegram).await? {
        return Ok(Some(SkipReason::TelegramOff));
    }
    if !tenant.features().active(features::telegram_notifications).await? {
        return Ok(Some(SkipReason::NotOptedIn));
    }

    Ok(None)
}

/// Those of `user_ids` with a verified Telegram chat to send to.
pub async fn connected_to_telegram(user_ids: &[uuid::Uuid]) -> laravel::Result<Vec<uuid::Uuid>> {
    Ok(TelegramAccount::query()
        .filter(TelegramAccount::user_id.is_in(user_ids) & TelegramAccount::verified_at.is_not_null())
        .get()
        .await?
        .into_iter()
        .filter(|account| account.chat_id.is_some())
        .map(|account| account.user_id)
        .collect())
}

/// Pushes a new inbox notification to the person's open tabs once the transaction commits. The
/// delivery is committed by then and the bell rebuilds from it on the next load, so a push that
/// fails is logged rather than failing the request whose change already went through.
async fn announce(user_id: uuid::Uuid, notification: InboxItem) -> laravel::Result<()> {
    laravel::db::after_commit(move || async move {
        let id = notification.id;
        if let Err(error) = (InboxNotificationArrived { user_id, notification }).dispatch().await {
            tracing::warn!(%error, %user_id, delivery_id = %id, "Couldn't push an inbox notification");
        }

        Ok(())
    })
    .await
}

/// The notification's page on the organization's domain, if it leads anywhere.
pub fn url_for(tenant: &Tenant, path: Option<&str>) -> Option<String> {
    path.map(|path| url_on(&laravel::config().app.url, &tenant.domain, path))
}

/// A notification as a Telegram message: whose it is, what happened, and a link to it.
pub fn telegram_message(tenant: &Tenant, title: &str, body: &str, url: Option<&str>) -> String {
    let mut html = format!(
        "<b>{}</b>\n<b>{}</b>\n{}",
        escape(&tenant.name),
        escape(title),
        escape(body)
    );
    if let Some(url) = url {
        html.push_str(&format!("\n<a href=\"{}\">Open in Paperless</a>", escape(url)));
    }

    html
}
