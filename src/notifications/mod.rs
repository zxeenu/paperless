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
use crate::i18n::Text;
use crate::models::{
    DeliveryStatus, DynamicTenantConfig, NotificationChannel, NotificationDelivery, NotificationSettings,
    NotificationType, SkipReason, TelegramAccount, Tenant, TenantUser, User,
};
use crate::telegram::escape;

/// What to tell people: one of the [`NotificationType`]s, in words.
pub struct Notification {
    pub r#type: NotificationType,
    /// Written in the organization's notification language when it's sent.
    pub title: Text,
    pub body: Text,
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
    /// The organization's notification language, which the email's own words are in too.
    pub language: String,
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
    let telegram = match tenant {
        Some(tenant) => telegram_unavailable(tenant).await?.is_none(),
        None => feature::active(features::telegram).await?,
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
    let language = DynamicTenantConfig::notification_language(tenant_id).await?;
    deliver(
        tenant_id,
        user_ids,
        &notification,
        &language,
        Settings::Apply,
        &NotificationChannel::ALL,
    )
    .await
}

/// A test for a platform admin to send themself.
pub struct Test<'a> {
    /// The general test notification ([`NotificationType::Test`]), or a sample of another type in
    /// its own words, filled with made-up values.
    pub r#type: NotificationType,
    /// Codes from [`crate::i18n::LANGUAGES`], one notification each.
    pub languages: &'a [&'a str],
    pub channels: &'a [NotificationChannel],
}

/// Sends `user` the test in each of its languages, on its channels, through the outbox like any
/// other notification, so it shows the relay, the queue, the mailer and the bot all work.
/// Settings don't apply; a channel that can't reach them (Telegram off, or not connected) is
/// recorded as skipped, saying why.
pub async fn send_test(tenant_id: uuid::Uuid, user: &User, test: Test<'_>) -> laravel::Result<()> {
    let notification = sample(test.r#type, &user.name);
    for language in test.languages {
        deliver(
            tenant_id,
            &[user.id],
            &notification,
            language,
            Settings::Ignore,
            test.channels,
        )
        .await?;
    }

    Ok(())
}

/// `r#type` in the words it's sent in, with made-up values and `actor` as whoever acted. Where a
/// type has several wordings, the most common one. It leads to the inbox, as there's nothing
/// real to open. Sent as a test, and shown as a preview.
pub fn sample(r#type: NotificationType, actor: &str) -> Notification {
    use NotificationType::*;

    let workflow = "Sample workflow";
    let level = "Level 1";
    let reason = "This is a test.";
    let (title, body) = match r#type {
        Test => (
            crate::text!("notifications.testTitle"),
            crate::text!("notifications.testBody"),
        ),
        SignatureRequested => (
            crate::text!("notifications.yourSignatureIsNeeded"),
            crate::text!(
                "notifications.askedYouToSign",
                actor = actor,
                filename = "sample.pdf",
                levelName = level
            ),
        ),
        SignatureReminder => (
            crate::text!("notifications.yourSignatureIsStill"),
            crate::text!(
                "notifications.stillWaitingDays",
                workflow = workflow,
                levelName = level,
                days = 3
            ),
        ),
        WorkflowApproved => (
            crate::text!("notifications.workflowApproved2"),
            crate::text!("notifications.everyoneApproved2", workflow = workflow),
        ),
        WorkflowRejected => (
            crate::text!("notifications.workflowRejected2"),
            crate::text!(
                "notifications.rejected2",
                actor = actor,
                workflow = workflow,
                reason = reason
            ),
        ),
        SignedCopyReady => (
            crate::text!("notifications.signedCopyReady2"),
            crate::text!("notifications.theSignedCopyOf", workflow = workflow),
        ),
        RecallRequested => (
            crate::text!("notifications.aRecallNeedsYour"),
            crate::text!(
                "notifications.askedToRecall2",
                actor = actor,
                workflow = workflow,
                reason = reason
            ),
        ),
        RecallDecided => (
            crate::text!("notifications.recallApproved"),
            crate::text!("notifications.recallApprovedBody", actor = actor, workflow = workflow),
        ),
        WorkflowRecalled => (
            crate::text!("notifications.workflowRecalled2"),
            crate::text!(
                "notifications.recalledSoItNo",
                recalledBy = actor,
                workflow = workflow,
                reason = reason
            ),
        ),
        UploadFailed => (
            crate::text!("notifications.wasntUploaded2", filename = "sample.pdf"),
            crate::text!("notifications.theUploadOfNever", filename = "sample.pdf"),
        ),
        WorkflowCancelled => (
            crate::text!("notifications.workflowCancelled2"),
            crate::text!(
                "notifications.cancelledSoItNo",
                actor = actor,
                workflow = workflow,
                reason = reason
            ),
        ),
        SignatoriesChanged => (
            crate::text!("notifications.youWereAddedAs"),
            crate::text!(
                "notifications.addedYouToYoull",
                actor = actor,
                workflow = workflow,
                levelName = level
            ),
        ),
        UsageWarning => (
            crate::text!("notifications.storageNearlyFull"),
            crate::text!("notifications.usageOfLimit", used = "8.2 GB", limit = "10 GB"),
        ),
        RequestDecided => (
            crate::text!("notifications.requestApproved"),
            crate::text!("notifications.approvedPaid", what = "Standard, monthly"),
        ),
        PaymentReviewed => (
            crate::text!("notifications.paymentApproved"),
            crate::text!(
                "notifications.paymentApprovedBody",
                amount = "MVR 324.00",
                what = "Standard, monthly"
            ),
        ),
        Invoice => (
            crate::text!("notifications.invoiceDueSoon", number = "INV-2027-0001"),
            crate::text!(
                "notifications.invoiceDueSoonBody",
                amount = "MVR 324.00",
                due = "2027-01-15"
            ),
        ),
        TermEnding => (
            crate::text!("notifications.planEnds", ends = "2027-01-31"),
            crate::text!("notifications.planEndsBody", plan = "Standard"),
        ),
        FolderOwnerChanged => (
            crate::text!("notifications.isNowYours2", name = "Sample folder"),
            crate::text!(
                "notifications.gaveYouTheFolder",
                by = actor,
                name = "Sample folder",
                previousOwner = actor
            ),
        ),
    };

    Notification {
        r#type,
        title,
        body,
        path: Some(crate::http::handlers::notifications::inbox_page::path()),
    }
}

/// Whether people's notification settings decide which channels a notification goes out on.
#[derive(PartialEq)]
enum Settings {
    Apply,
    Ignore,
}

async fn deliver(
    tenant_id: uuid::Uuid,
    user_ids: &[uuid::Uuid],
    notification: &Notification,
    language: &str,
    apply: Settings,
    channels: &[NotificationChannel],
) -> laravel::Result<()> {
    let mut user_ids = user_ids.to_vec();
    user_ids.sort();
    user_ids.dedup();

    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let title = notification.title.in_language(language);
    let body = notification.body.in_language(language);
    let users = User::query().filter(User::id.is_in(&user_ids)).get().await?;
    let members = TenantUser::members_among(tenant_id, &user_ids).await?;
    let settings = NotificationSettings::load(Some(tenant_id), &user_ids).await?;
    let telegram_off = telegram_unavailable(&tenant).await?;
    let on_telegram: Vec<uuid::Uuid> = if telegram_off.is_none() {
        connected_to_telegram(&user_ids).await?
    } else {
        Vec::new()
    };

    for user in &users {
        // Nothing reaches someone outside the organization, and Telegram is skipped for people it
        // can't reach. Each is kept as skipped, saying why.
        let unreachable = |channel: NotificationChannel| {
            if !members.contains(&user.id) {
                return Some(SkipReason::NotMember);
            }
            match channel {
                NotificationChannel::Telegram => {
                    telegram_off.or((!on_telegram.contains(&user.id)).then_some(SkipReason::NotConnected))
                }
                _ => None,
            }
        };

        for &channel in notification
            .r#type
            .channels()
            .iter()
            .filter(|channel| channels.contains(channel))
        {
            let resolved = settings.for_user(user.id, notification.r#type, channel);
            let turned_off = apply == Settings::Apply && !resolved.enabled;
            let skip_reason = unreachable(channel).or(turned_off.then_some(SkipReason::Setting));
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
                title: title.clone(),
                body: body.clone(),
                path: notification.path.clone(),
                language: language,
                next_attempt_at: (status == DeliveryStatus::Pending).then(|| now.clone()),
                sent_at: (status == DeliveryStatus::Sent).then_some(now),
            })
            .await?;

            if status == DeliveryStatus::Sent {
                InboxNotificationArrived {
                    user_id: user.id,
                    notification: InboxItem::from(&delivery),
                }
                .dispatch()
                .await?;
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
        .filter(|account| account.verified_chat_id().is_some())
        .map(|account| account.user_id)
        .collect())
}

/// The notification's page on the organization's domain, if it leads anywhere.
pub fn url_for(tenant: &Tenant, path: Option<&str>) -> Option<String> {
    path.map(|path| url_on(&laravel::config().app.url, &tenant.domain, path))
}

/// A notification as a Telegram message: whose it is, what happened, and a link to it.
pub fn telegram_message(organization: &str, language: &str, title: &str, body: &str, url: Option<&str>) -> String {
    let mut html = format!(
        "<b>{}</b>\n<b>{}</b>\n{}",
        escape(organization),
        escape(title),
        escape(body)
    );
    if let Some(url) = url {
        html.push_str(&format!(
            "\n<a href=\"{}\">{}</a>",
            escape(url),
            escape(&crate::i18n::translate(language, "mail.openInPaperless", &[]))
        ));
    }

    html
}
