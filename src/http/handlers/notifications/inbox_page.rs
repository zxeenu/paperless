use laravel::auth::Authenticated;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{NotificationDelivery, User};
use crate::notifications::InboxItem;
use crate::tenancy::current_tenant_id;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct InboxQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Only what hasn't been read.
    #[default]
    pub unread: bool,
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
}

/// Everything sent to the person in the app, in this organization, newest first.
#[get(path = "/notifications", group = Web, props = InboxPageProps, query = InboxQuery)]
pub async fn handler(user: Authenticated<User>, Query(filters): Query<InboxQuery>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(404))?;

    let paginator = NotificationDelivery::inbox(tenant_id, user.id)
        .filter(filters.unread.then(|| NotificationDelivery::read_at.is_null()))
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
            filters,
        },
    ))
}
