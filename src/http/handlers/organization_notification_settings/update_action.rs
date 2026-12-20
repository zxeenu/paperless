use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use route_macros::put;

use super::ensure_organization_may_change;
use crate::http::handlers::notifications::ensure_channel_available;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{
    NotificationChannel, NotificationSettingPolicy, NotificationType, Rule, TenantNotificationSetting, User,
};
use crate::tenancy::CurrentTenant;

/// A notification's setting at the platform or organization level.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateNotificationRuleRequest {
    pub enabled: bool,
    /// Whether the level below may change it.
    pub overridable: bool,
}

/// Sets one notification on one channel for the organization's members.
#[put(
    path = "/organization/notification-settings/{type}/{channel}",
    group = Web,
    body = UpdateNotificationRuleRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    Params((r#type, channel)): Params<(NotificationType, NotificationChannel)>,
    request: ValidRequest<UpdateNotificationRuleRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(NotificationSettingPolicy::manage, ()).await?;

    ensure_channel_available(Some(tenant.id), channel).await?;
    ensure_organization_may_change(tenant.id, r#type, channel).await?;

    let rule = Rule {
        enabled: request.enabled,
        overridable: request.overridable,
    };
    TenantNotificationSetting::set(tenant.id, r#type, channel, rule, user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!(
                "organization.byIsSaved2",
                notification = r#type.label(),
                channel = channel.label().to_lowercase()
            )),
        )
        .back())
}
