use laravel::auth::Authenticated;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use super::ensure_member_may_change;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{NotificationChannel, NotificationType, User, UserNotificationSetting};
use crate::tenancy::CurrentTenant;

/// Goes back to the organization's choice for one notification on one channel.
#[delete(
    path = "/settings/notifications/{type}/{channel}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
) -> laravel::Result<HttpResponse> {
    ensure_member_may_change(tenant.id, r#type, channel).await?;

    UserNotificationSetting::reset(tenant.id, user.id, r#type, channel).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!(
                "settings.byFollowsTheOrganization",
                notification = r#type.label(),
                channel = channel.label().to_lowercase()
            )),
        )
        .back())
}
