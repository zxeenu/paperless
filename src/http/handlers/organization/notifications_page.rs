use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Query;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use laravel::db::sqlx::types::uuid;

use crate::http::handlers::notifications::{
    NotificationDeliveryItem, NotificationSettingItem, NotificationTypeOption, SettingsLevel, deliveries,
    member_options, narrowed, setting_items, type_options,
};
use crate::http::handlers::organization::Owner;
use crate::models::Tenant;
use crate::models::{
    NotificationChannel, NotificationDelivery, NotificationSettingPolicy, NotificationSettings, NotificationType, User,
};
use crate::notifications::available_channels;
use crate::tenancy::current_tenant_id;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationNotificationsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Only what went to this member.
    pub user_id: Option<uuid::Uuid>,
    pub channel: Option<NotificationChannel>,
    pub r#type: Option<NotificationType>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationNotificationsPageProps {
    pub title: String,
    pub settings: Vec<NotificationSettingItem>,
    /// What was sent, or skipped, to the organization's members.
    pub deliveries: Vec<NotificationDeliveryItem>,
    pub filters: OrganizationNotificationsQuery,
    pub members: Vec<Owner>,
    pub type_options: Vec<NotificationTypeOption>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

/// The organization's notification settings, and what went out.
#[get(
    path = "/organization/notifications",
    group = Web,
    props = OrganizationNotificationsPageProps,
    query = OrganizationNotificationsQuery
)]
pub async fn handler(
    user: Authenticated<User>,
    Query(filters): Query<OrganizationNotificationsQuery>,
) -> laravel::Result<Page> {
    user.authorize(NotificationSettingPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let settings = NotificationSettings::load(Some(tenant_id), &[]).await?;
    let paginator = deliveries(narrowed(
        NotificationDelivery::query().filter(NotificationDelivery::tenant_id.eq(tenant_id)),
        filters.user_id,
        filters.channel,
        filters.r#type,
    ))
    .paginate(50)
    .await?;

    Ok(inertia::render(
        "Organization/Notifications",
        OrganizationNotificationsPageProps {
            title: "Notifications".to_string(),
            settings: setting_items(
                &settings,
                SettingsLevel::Organization,
                &available_channels(Some(&Tenant::find_or_fail(tenant_id).await?)).await?,
            ),
            current_page: paginator.current_page(),
            last_page: paginator.last_page(),
            per_page: paginator.per_page(),
            total: paginator.total(),
            deliveries: paginator
                .into_items()
                .iter()
                .map(NotificationDeliveryItem::from)
                .collect(),
            members: member_options(tenant_id).await?,
            type_options: type_options(),
            filters,
        },
    ))
}
