use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::messages::Message;
use crate::models::{NotificationDelivery, User};

/// Puts a failed email or Telegram notification, in any organization, back in the outbox to be
/// sent again.
#[post(
    path = "/platform/notification-deliveries/{notification_delivery}/retries",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(delivery): Bound<NotificationDelivery>,
) -> laravel::Result<HttpResponse> {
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
