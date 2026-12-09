use laravel::Enum;
use laravel::auth::Authenticated;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::{Deserialize, Serialize};

use crate::models::{NotificationChannel, NotificationDelivery, TelegramAccount, User};
use crate::notifications::InboxItem;
use crate::tenancy::current_tenant_id;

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
    /// Whether they connected Telegram, so it's worth a filter of its own.
    pub has_telegram: bool,
}

/// What was sent to the person in this organization, newest first: in the app, by email, to
/// Telegram, or all of them.
#[get(path = "/notifications", group = Web, props = InboxPageProps, query = InboxQuery)]
pub async fn handler(user: Authenticated<User>, Query(filters): Query<InboxQuery>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(404))?;

    let received = NotificationDelivery::received(tenant_id, user.id);
    let listed = match filters.channel {
        InboxChannel::InApp => received.filter(NotificationDelivery::channel.eq(NotificationChannel::InApp)),
        InboxChannel::Email => received.filter(NotificationDelivery::channel.eq(NotificationChannel::Email)),
        InboxChannel::Telegram => received.filter(NotificationDelivery::channel.eq(NotificationChannel::Telegram)),
        InboxChannel::All => received,
    };
    let paginator = listed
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
            unread_count: NotificationDelivery::unread_count(tenant_id, user.id).await?,
            current_page: paginator.current_page(),
            last_page: paginator.last_page(),
            per_page: paginator.per_page(),
            total: paginator.total(),
            notifications: paginator.into_items().iter().map(InboxItem::from).collect(),
            has_telegram: TelegramAccount::for_user(user.id)
                .await?
                .is_some_and(|account| account.verified_at.is_some()),
            filters,
        },
    ))
}
