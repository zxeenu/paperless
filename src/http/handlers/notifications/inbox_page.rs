use laravel::Enum;
use laravel::auth::Authenticated;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::{Deserialize, Serialize};

use crate::models::{NotificationChannel, NotificationDelivery, User};
use crate::notifications::{InboxItem, available_channels};
use crate::tenancy::CurrentTenant;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct InboxQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Only what hasn't been read. In-app notifications only: email has no read state here.
    #[default]
    pub unread: bool,
    /// Which channel's notifications to list.
    #[default]
    pub channel: InboxChannel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InboxChannel {
    #[default]
    InApp,
    Email,
    Telegram,
    All,
}

impl InboxChannel {
    /// The one channel listed, or `None` for all of them.
    fn channel(self) -> Option<NotificationChannel> {
        match self {
            InboxChannel::InApp => Some(NotificationChannel::InApp),
            InboxChannel::Email => Some(NotificationChannel::Email),
            InboxChannel::Telegram => Some(NotificationChannel::Telegram),
            InboxChannel::All => None,
        }
    }
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct InboxPageProps {
    pub title: String,
    pub notifications: Vec<InboxItem>,
    pub unread_count: u64,
    pub filters: InboxQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
    /// Whether this organization sends notifications to Telegram, so it gets a filter of its own.
    pub telegram_available: bool,
}

/// What was sent to the person in this organization, newest first: in the app, by email, to
/// Telegram, or all of them.
#[get(path = "/notifications", group = Web, props = InboxPageProps, query = InboxQuery)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Query(filters): Query<InboxQuery>,
) -> laravel::Result<Page> {
    let paginator = NotificationDelivery::received(tenant.id, user.id)
        .filter(
            filters
                .channel
                .channel()
                .map(|channel| NotificationDelivery::channel.eq(channel)),
        )
        .filter(
            (filters.unread && filters.channel == InboxChannel::InApp).then(|| NotificationDelivery::read_at.is_null()),
        )
        .order_by(NotificationDelivery::created_at.desc())
        .order_by(NotificationDelivery::id.desc())
        .paginate(25)
        .await?;

    Ok(inertia::render(
        "Notifications/Index",
        InboxPageProps {
            title: "Notifications".to_string(),
            unread_count: NotificationDelivery::unread_count(tenant.id, user.id).await?,
            current_page: paginator.current_page(),
            last_page: paginator.last_page(),
            per_page: paginator.per_page(),
            total: paginator.total(),
            notifications: paginator.into_items().iter().map(InboxItem::from).collect(),
            telegram_available: available_channels(Some(&tenant))
                .await?
                .contains(&NotificationChannel::Telegram),
            filters,
        },
    ))
}
