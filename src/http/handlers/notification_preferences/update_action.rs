use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use route_macros::put;

use super::ensure_member_may_change;
use crate::http::handlers::notifications::ensure_channel_available;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{NotificationChannel, NotificationType, User, UserNotificationSetting};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateNotificationPreferenceRequest {
    pub enabled: bool,
}

/// Turns one notification on or off for the person, on one channel.
#[put(
    path = "/settings/notifications/{type}/{channel}",
    group = Web,
    body = UpdateNotificationPreferenceRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
    request: ValidRequest<UpdateNotificationPreferenceRequest>,
) -> laravel::Result<HttpResponse> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    ensure_channel_available(Some(tenant_id), channel).await?;
    ensure_member_may_change(tenant_id, r#type, channel).await?;

    UserNotificationSetting::set(tenant_id, user.id, r#type, channel, request.enabled).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(if request.enabled {
                crate::tr!(
                    "settings.notificationTurnedOn",
                    notification = r#type.label(),
                    channel = channel.label().to_lowercase()
                )
            } else {
                crate::tr!(
                    "settings.notificationTurnedOff",
                    notification = r#type.label(),
                    channel = channel.label().to_lowercase()
                )
            }),
        )
        .back())
}
