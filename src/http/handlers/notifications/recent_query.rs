use laravel::auth::Authenticated;
use laravel::http::Json;
use route_macros::get;
use serde::Serialize;

use crate::models::{NotificationDelivery, User};
use crate::notifications::InboxItem;
use crate::tenancy::CurrentTenant;

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecentNotifications {
    pub notifications: Vec<InboxItem>,
    pub unread_count: u64,
}

/// The latest few inbox notifications, for the bell's menu.
#[get(path = "/notifications/recent", group = Web, responses(StatusCode::OK))]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
) -> laravel::Result<Json<RecentNotifications>> {
    let notifications = NotificationDelivery::inbox(tenant.id, user.id)
        .order_by(NotificationDelivery::created_at.desc())
        .order_by(NotificationDelivery::id.desc())
        .limit(8)
        .get()
        .await?;

    Ok(Json(RecentNotifications {
        notifications: notifications.iter().map(InboxItem::from).collect(),
        unread_count: NotificationDelivery::unread_count(tenant.id, user.id).await?,
    }))
}
