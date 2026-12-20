use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use route_macros::delete;

use super::ensure_organization_may_change;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{
    NotificationChannel, NotificationSettingPolicy, NotificationType, TenantNotificationSetting, User,
};
use crate::tenancy::CurrentTenant;

/// Goes back to the platform's choice for one notification on one channel.
#[delete(
    path = "/organization/notification-settings/{type}/{channel}",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
) -> laravel::Result<HttpResponse> {
    user.authorize(NotificationSettingPolicy::manage, ()).await?;

    ensure_organization_may_change(tenant.id, r#type, channel).await?;

    TenantNotificationSetting::reset(tenant.id, r#type, channel).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!(
                "organization.byFollowsThePlatform",
                notification = r#type.label(),
                channel = channel.label().to_lowercase()
            )),
        )
        .back())
}
