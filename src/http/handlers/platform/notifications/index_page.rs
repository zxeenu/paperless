use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::notifications::{
    NotificationDeliveryItem, NotificationSettingItem, SettingsLevel, deliveries, setting_items,
};
use crate::http::handlers::platform::TenantOption;
use crate::models::{NotificationDelivery, NotificationSettings, Tenant, User};

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformNotificationsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Only what went to this organization's members.
    pub tenant_id: Option<uuid::Uuid>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformNotificationsPageProps {
    pub title: String,
    pub settings: Vec<NotificationSettingItem>,
    /// What was sent, or skipped, in every organization.
    pub deliveries: Vec<NotificationDeliveryItem>,
    pub tenant_options: Vec<TenantOption>,
    pub filters: PlatformNotificationsQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

/// The platform's notification settings, and what went out everywhere.
#[get(
    path = "/platform/notifications",
    group = Platform,
    props = PlatformNotificationsPageProps,
    query = PlatformNotificationsQuery
)]
pub async fn handler(
    _admin: Authenticated<User>,
    Query(filters): Query<PlatformNotificationsQuery>,
) -> laravel::Result<Page> {
    let settings = NotificationSettings::load(None, &[]).await?;
    let paginator = deliveries(
        NotificationDelivery::query().filter(
            filters
                .tenant_id
                .map(|tenant_id| NotificationDelivery::tenant_id.eq(tenant_id)),
        ),
    )
    .paginate(50)
    .await?;
    let tenants = Tenant::query().order_by(Tenant::name.asc()).get().await?;

    Ok(inertia::render(
        "Platform/Notifications/Index",
        PlatformNotificationsPageProps {
            title: "Notifications".to_string(),
            settings: setting_items(&settings, SettingsLevel::Platform),
            current_page: paginator.current_page(),
            last_page: paginator.last_page(),
            per_page: paginator.per_page(),
            total: paginator.total(),
            deliveries: paginator
                .into_items()
                .iter()
                .map(NotificationDeliveryItem::from)
                .collect(),
            tenant_options: tenants.iter().map(TenantOption::from).collect(),
            filters,
        },
    ))
}
