use laravel::auth::Authenticated;
use laravel::http::Json;
use laravel::http::StatusCode;
use route_macros::get;
use serde::Serialize;

use crate::models::{NotificationDelivery, User};
use crate::notifications::InboxItem;
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecentNotifications {
    pub notifications: Vec<InboxItem>,
    pub unread_count: u64,
}

/// The latest few inbox notifications, for the bell's menu.
#[get(path = "/notifications/recent", group = Web, responses(StatusCode::OK))]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Json<RecentNotifications>> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    let notifications = NotificationDelivery::inbox(tenant_id, user.id)
        .order_by(NotificationDelivery::created_at.desc())
        .order_by(NotificationDelivery::id.desc())
        .limit(8)
        .get()
        .await?;

    Ok(Json(RecentNotifications {
        notifications: notifications.iter().map(InboxItem::from).collect(),
        unread_count: NotificationDelivery::unread_count(tenant_id, user.id).await?,
    }))
}
