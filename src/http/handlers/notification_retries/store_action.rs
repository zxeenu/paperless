use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::messages::Message;
use crate::models::{NotificationDelivery, NotificationSettingPolicy, User};

/// Puts a failed email or Telegram notification to one of the organization's members back in the
/// outbox, to be sent again. For those who manage the organization's notifications.
#[post(
    path = "/notification-deliveries/{notification_delivery}/retries",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(EnsureTenantOwnership::<NotificationDelivery>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(delivery): Bound<NotificationDelivery>,
) -> laravel::Result<HttpResponse> {
    user.authorize(NotificationSettingPolicy::manage, ()).await?;

    if !delivery.retry().await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            "Only a notification that failed can be sent again."
        );
    }

    Ok(inertia
        .flash("message", Message::info("The notification will be sent again shortly."))
        .back())
}
