use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use route_macros::put;

use crate::http::handlers::notifications::ensure_channel_available;
use crate::http::handlers::organization_notification_settings::update_action::UpdateNotificationRuleRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{NotificationChannel, NotificationType, PlatformNotificationSetting, Rule, User};

/// Sets one notification on one channel for every organization.
#[put(
    path = "/platform/notification-settings/{type}/{channel}",
    group = Platform,
    body = UpdateNotificationRuleRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
    request: ValidRequest<UpdateNotificationRuleRequest>,
) -> laravel::Result<HttpResponse> {
    ensure_channel_available(None, channel).await?;

    let rule = Rule {
        enabled: request.enabled,
        overridable: request.overridable,
    };
    PlatformNotificationSetting::set(r#type, channel, rule, admin.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!(
                "{} by {} is saved.",
                r#type.label(),
                channel.label().to_lowercase()
            )),
        )
        .back())
}
