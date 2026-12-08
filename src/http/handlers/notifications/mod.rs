//! The inbox behind the bell, and what the notification settings pages share.

pub mod inbox_page;
pub mod recent_query;

use laravel::db::sqlx::types::uuid;
use serde::Serialize;

use crate::http::handlers::organization::Owner;
use crate::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationSettings, NotificationType, Rule,
    SettingLevel,
};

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

/// Every notification on every channel, as `level` sees it.
pub(crate) fn setting_items(settings: &NotificationSettings, level: SettingsLevel) -> Vec<NotificationSettingItem> {
    NotificationType::ALL
        .into_iter()
        .flat_map(|r#type| r#type.channels().iter().map(move |&channel| (r#type, channel)))
        .map(|(r#type, channel)| {
            let (enabled, overridable, is_set, can_change, decided_by) = match level {
                SettingsLevel::Platform => {
                    let rule = settings.platform_rule(r#type, channel);
                    (
                        rule.unwrap_or(Rule::DEFAULT).enabled,
                        rule.unwrap_or(Rule::DEFAULT).overridable,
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
            title: delivery.title.clone(),
            body: delivery.body.clone(),
            read_at: delivery.read_at.as_ref().map(ToString::to_string),
            created_at: delivery.created_at.to_string(),
        }
    }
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
