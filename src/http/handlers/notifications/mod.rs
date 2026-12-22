//! The inbox behind the bell, and what the notification settings pages share.

pub mod inbox_page;
pub mod recent_query;

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::mail;
use serde::Serialize;

use crate::http::cross_domain::url_on;
use crate::http::handlers::organization::Owner;
use crate::models::Language;
use crate::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationSettings, NotificationType, Rule,
    SettingLevel, SkipReason, Tenant,
};
use crate::notifications::{NotificationEmail, available_channels};

/// One notification on one channel, as a settings grid shows it at one level.
#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationSettingItem {
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub label: String,
    pub description: String,
    pub channel_label: String,
    /// Whether it goes out, as things stand at this level.
    pub enabled: bool,
    /// Whether the level below may change it. Always `false` for a member's own settings.
    pub overridable: bool,
    /// Whether this level chose, rather than inheriting from the level above.
    pub is_set: bool,
    /// Whether this level may change it.
    pub can_change: bool,
    pub decided_by: SettingLevel,
}

/// Whose settings a grid shows.
#[derive(Clone, Copy)]
pub(crate) enum SettingsLevel {
    Platform,
    Organization,
    Member(uuid::Uuid),
}

/// Every notification on each of `channels`, as `level` sees it.
pub(crate) fn setting_items(
    settings: &NotificationSettings,
    level: SettingsLevel,
    channels: &[NotificationChannel],
) -> Vec<NotificationSettingItem> {
    NotificationType::ALL
        .into_iter()
        .flat_map(|r#type| r#type.channels().iter().map(move |&channel| (r#type, channel)))
        .filter(|(_, channel)| channels.contains(channel))
        .map(|(r#type, channel)| {
            let (enabled, overridable, is_set, can_change, decided_by) = match level {
                SettingsLevel::Platform => {
                    let rule = settings.platform_rule(r#type, channel);
                    let shown = rule.unwrap_or(Rule::default_for(r#type, channel));
                    (
                        shown.enabled,
                        shown.overridable,
                        rule.is_some(),
                        true,
                        if rule.is_some() {
                            SettingLevel::Platform
                        } else {
                            SettingLevel::Default
                        },
                    )
                }
                SettingsLevel::Organization => {
                    let resolved = settings.for_organization(r#type, channel);
                    let can_change = settings.organization_may_change(r#type, channel);
                    (
                        resolved.enabled,
                        settings.member_may_change(r#type, channel),
                        settings.tenant_rule(r#type, channel).is_some(),
                        can_change,
                        resolved.decided_by,
                    )
                }
                SettingsLevel::Member(user_id) => {
                    let resolved = settings.for_user(user_id, r#type, channel);
                    (
                        resolved.enabled,
                        false,
                        settings.user_choice(user_id, r#type, channel).is_some(),
                        settings.member_may_change(r#type, channel),
                        resolved.decided_by,
                    )
                }
            };

            NotificationSettingItem {
                r#type,
                channel,
                label: r#type.label().to_string(),
                description: r#type.description().to_string(),
                channel_label: channel.label().to_string(),
                enabled,
                overridable,
                is_set,
                can_change,
                decided_by,
            }
        })
        .collect()
}

/// Refuses with `404` a channel that isn't available to the organization, or to the platform
/// without one: Telegram while it's switched off.
pub(crate) async fn ensure_channel_available(
    tenant_id: Option<uuid::Uuid>,
    channel: NotificationChannel,
) -> laravel::Result<()> {
    let tenant = match tenant_id {
        Some(tenant_id) => Some(Tenant::find_or_fail(tenant_id).await?),
        None => None,
    };
    if !available_channels(tenant.as_ref()).await?.contains(&channel) {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(())
}

/// A delivery, as the organization's and the platform's notification pages list it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationDeliveryItem {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user: Owner,
    pub r#type: NotificationType,
    pub channel: NotificationChannel,
    pub status: DeliveryStatus,
    pub skipped_by: Option<SettingLevel>,
    pub skip_reason: Option<SkipReason>,
    /// Attempts to send it by email or Telegram so far.
    pub attempts: i32,
    /// Why the last attempt failed, while it's retried or once it has failed.
    pub last_error: Option<String>,
    pub title: String,
    pub body: String,
    pub read_at: Option<String>,
    pub created_at: String,
}

impl From<&NotificationDelivery> for NotificationDeliveryItem {
    fn from(delivery: &NotificationDelivery) -> Self {
        NotificationDeliveryItem {
            id: delivery.id,
            tenant_id: delivery.tenant_id,
            user: Owner::from(&*delivery.user),
            r#type: delivery.r#type,
            channel: delivery.channel,
            status: delivery.status,
            skipped_by: delivery.skipped_by,
            skip_reason: delivery.skip_reason,
            attempts: delivery.attempts,
            last_error: delivery.last_error.clone(),
            title: delivery.title.clone(),
            body: delivery.body.clone(),
            read_at: delivery.read_at.as_ref().map(ToString::to_string),
            created_at: delivery.created_at.to_string(),
        }
    }
}

/// A notification type, for the lists' filters.
#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationTypeOption {
    pub value: NotificationType,
    pub label: String,
}

pub(crate) fn type_options() -> Vec<NotificationTypeOption> {
    NotificationType::ALL
        .into_iter()
        .chain([NotificationType::Test])
        .map(|value| NotificationTypeOption {
            value,
            label: value.label().to_string(),
        })
        .collect()
}

/// Narrows deliveries to one person, channel or type, for whichever are chosen.
pub(crate) fn narrowed(
    query: laravel::db::Builder<NotificationDelivery>,
    user_id: Option<uuid::Uuid>,
    channel: Option<NotificationChannel>,
    r#type: Option<NotificationType>,
) -> laravel::db::Builder<NotificationDelivery> {
    query
        .filter(user_id.map(|user_id| NotificationDelivery::user_id.eq(user_id)))
        .filter(channel.map(|channel| NotificationDelivery::channel.eq(channel)))
        .filter(r#type.map(|r#type| NotificationDelivery::r#type.eq(r#type)))
}

/// The organization's members, by name, to choose whose notifications to see.
pub(crate) async fn member_options(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Owner>> {
    let member_ids = crate::models::TenantUser::query()
        .filter(crate::models::TenantUser::tenant_id.eq(tenant_id))
        .pluck(crate::models::TenantUser::user_id)
        .await?;

    Ok(crate::models::User::query()
        .filter(crate::models::User::id.is_in(&member_ids))
        .order_by(crate::models::User::name.asc())
        .get()
        .await?
        .iter()
        .map(Owner::from)
        .collect())
}

/// The deliveries, newest first, with who they were for.
pub(crate) fn deliveries(
    query: laravel::db::Builder<NotificationDelivery>,
) -> laravel::db::Builder<NotificationDelivery> {
    query
        .with(NotificationDelivery::user)
        .order_by(NotificationDelivery::created_at.desc())
        .order_by(NotificationDelivery::id.desc())
}

/// A language Paperless writes notifications in.
#[derive(Serialize, schemars::JsonSchema)]
pub struct LanguageOption {
    pub code: String,
    /// In English, such as `Dhivehi`.
    pub name: String,
}

/// The languages an organization may turn on that Paperless writes notifications in, English
/// first: those the platform has turned on.
pub async fn enabled_language_options() -> laravel::Result<Vec<LanguageOption>> {
    let enabled = Language::enabled_codes().await?;

    Ok(language_options()
        .await?
        .into_iter()
        .filter(|option| option.code == Language::ENGLISH || enabled.contains(&option.code))
        .collect())
}

/// The languages Paperless writes notifications in, English first.
pub async fn language_options() -> laravel::Result<Vec<LanguageOption>> {
    let languages = Language::query().get().await?;

    Ok(crate::i18n::LANGUAGES
        .iter()
        .map(|(code, _)| LanguageOption {
            code: code.to_string(),
            name: match *code {
                Language::ENGLISH => "English".to_string(),
                code => languages
                    .iter()
                    .find(|language| language.code == code)
                    .map_or_else(|| code.to_string(), |language| language.name.clone()),
            },
        })
        .collect())
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationPreviews {
    /// One per language shown, English first.
    pub previews: Vec<NotificationPreview>,
    /// The channels to show it on.
    pub channels: Vec<NotificationChannel>,
    /// The language to show first: the one the organization's notifications are written in.
    pub language: String,
}

/// One notification as each channel shows it, in one language.
#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationPreview {
    pub language: String,
    pub language_name: String,
    pub rtl: bool,
    /// What the inbox shows.
    pub title: String,
    pub body: String,
    pub email_subject: String,
    /// The email's HTML body, rendered by the mailer as it's sent.
    pub email_html: String,
    /// The email's plain-text body, for mail clients that don't show HTML.
    pub email_text: String,
    /// The Telegram message in Telegram's HTML, which has only `<b>` and `<a>`.
    pub telegram: String,
}

/// Who a preview is shown to: the platform sees every language and channel, an organization only
/// those it has or could turn on.
pub struct PreviewFor<'a> {
    pub actor: &'a str,
    pub organization: &'a str,
    pub domain: &'a str,
    /// The language to open on.
    pub language: String,
    pub languages: Vec<LanguageOption>,
    pub channels: Vec<NotificationChannel>,
}

/// A sample of `r#type` as each of `to`'s channels shows it, in each of its languages, as sent
/// from its organization on its domain, with its actor as whoever acted.
pub async fn previews(r#type: NotificationType, to: PreviewFor<'_>) -> laravel::Result<NotificationPreviews> {
    let PreviewFor {
        actor,
        organization,
        domain,
        language,
        languages,
        channels,
    } = to;
    let sample = crate::notifications::sample(r#type, actor);
    let url = sample
        .path
        .as_deref()
        .map(|path| url_on(&laravel::config().app.url, domain, path));

    let previews = languages
        .into_iter()
        .map(|option| {
            let title = sample.title.in_language(&option.code);
            let body = sample.body.in_language(&option.code);
            let email = mail::render(NotificationEmail {
                language: option.code.clone(),
                subject: title.clone(),
                body: body.clone(),
                url: url.clone(),
                organization: organization.to_string(),
            })?;

            Ok(NotificationPreview {
                rtl: crate::i18n::rtl(&option.code),
                email_subject: email.subject().to_string(),
                email_html: email.html().unwrap_or_default().to_string(),
                email_text: email.text().unwrap_or_default().to_string(),
                telegram: crate::notifications::telegram_message(
                    organization,
                    &option.code,
                    &title,
                    &body,
                    url.as_deref(),
                ),
                title,
                body,
                language: option.code,
                language_name: option.name,
            })
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(NotificationPreviews {
        previews,
        channels,
        language,
    })
}
