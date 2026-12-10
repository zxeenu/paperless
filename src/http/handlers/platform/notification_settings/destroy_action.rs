use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{NotificationChannel, NotificationType, PlatformNotificationSetting, User};

/// Goes back to the default for one notification on one channel: on, and changeable below.
#[delete(
    path = "/platform/notification-settings/{type}/{channel}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
) -> laravel::Result<HttpResponse> {
    PlatformNotificationSetting::reset(r#type, channel).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} by {} is back to its default.",
                r#type.label(),
                channel.label().to_lowercase()
            )),
        )
        .back())
}
