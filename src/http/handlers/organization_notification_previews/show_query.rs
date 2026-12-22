use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Json;
use laravel::routing::Params;
use route_macros::get;

use crate::http::handlers::notifications::{NotificationPreviews, PreviewFor, enabled_language_options, previews};
use crate::models::{DynamicTenantConfig, NotificationSettingPolicy, NotificationType, User};
use crate::notifications::available_channels;
use crate::tenancy::CurrentTenant;

/// A sample of one notification type as this organization sends it, on the channels it has and in
/// the languages it may turn on. For those who manage its notifications.
#[get(
    path = "/organization/notification-previews/{type}",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Params(r#type): Params<NotificationType>,
) -> laravel::Result<Json<NotificationPreviews>> {
    user.authorize(NotificationSettingPolicy::manage, ()).await?;

    Ok(Json(
        previews(
            r#type,
            PreviewFor {
                actor: &user.name,
                organization: &tenant.name,
                domain: &tenant.domain,
                language: DynamicTenantConfig::notification_language(tenant.id).await?,
                languages: enabled_language_options().await?,
                channels: available_channels(Some(&tenant)).await?,
            },
        )
        .await?,
    ))
}
