use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use super::ensure_member_may_change;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{NotificationChannel, NotificationType, User, UserNotificationSetting};
use crate::tenancy::current_tenant_id;

/// Goes back to the organization's choice for one notification on one channel.
#[delete(
    path = "/settings/notifications/{type}/{channel}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
) -> laravel::Result<HttpResponse> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    ensure_member_may_change(tenant_id, r#type, channel).await?;

    UserNotificationSetting::reset(tenant_id, user.id, r#type, channel).await?;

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
