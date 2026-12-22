use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::notifications::{
    NotificationDeliveryItem, NotificationSettingItem, NotificationTypeOption, SettingsLevel, deliveries,
    member_options, narrowed, setting_items, type_options,
};
use crate::http::handlers::organization::Owner;
use crate::http::handlers::platform::TenantOption;
use crate::http::handlers::platform::notification_tests::organizations_of;
use crate::models::Language;
use crate::models::{NotificationChannel, NotificationDelivery, NotificationSettings, NotificationType, Tenant, User};
use crate::notifications::available_channels;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformNotificationsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Only what went to this organization's members.
    pub tenant_id: Option<uuid::Uuid>,
    /// Only what went to this person, in any organization unless one is chosen.
    pub user_id: Option<uuid::Uuid>,
    pub channel: Option<NotificationChannel>,
    pub r#type: Option<NotificationType>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformNotificationsPageProps {
    pub title: String,
    pub settings: Vec<NotificationSettingItem>,
    /// What was sent, or skipped, in every organization.
    pub deliveries: Vec<NotificationDeliveryItem>,
    pub tenant_options: Vec<TenantOption>,
    pub filters: PlatformNotificationsQuery,
    /// The chosen organization's members, to pick a person from.
    pub members: Vec<Owner>,
    /// The person chosen, so the page can name them even without an organization chosen.
    pub filtered_user: Option<Owner>,
    pub type_options: Vec<NotificationTypeOption>,
    /// The organizations the admin belongs to, to send their test notifications in.
    pub test_organizations: Vec<TenantOption>,
    /// The languages tests are sent in, one notification each.
    pub test_languages: Vec<TestLanguage>,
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
    admin: Authenticated<User>,
    Query(filters): Query<PlatformNotificationsQuery>,
) -> laravel::Result<Page> {
    let settings = NotificationSettings::load(None, &[]).await?;
    let paginator = deliveries(narrowed(
        // The platform's page lists deliveries in every organization.
        NotificationDelivery::unscoped().filter(
            filters
                .tenant_id
                .map(|tenant_id| NotificationDelivery::tenant_id.eq(tenant_id)),
        ),
        filters.user_id,
        filters.channel,
        filters.r#type,
    ))
    .paginate(50)
    .await?;
    let members = match filters.tenant_id {
        Some(tenant_id) => member_options(tenant_id).await?,
        None => Vec::new(),
    };
    let filtered_user = match filters.user_id {
        Some(user_id) => User::find(user_id).await?.as_ref().map(Owner::from),
        None => None,
    };
    let tenants = Tenant::query().order_by(Tenant::name.asc()).get().await?;

    Ok(inertia::render(
        "Platform/Notifications/Index",
        PlatformNotificationsPageProps {
            title: "Notifications".to_string(),
            settings: setting_items(&settings, SettingsLevel::Platform, &available_channels(None).await?),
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
            members,
            filtered_user,
            type_options: type_options(),
            test_organizations: organizations_of(admin.id).await?,
            test_languages: test_languages().await?,
            filters,
        },
    ))
}

/// A language Paperless writes notifications in.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TestLanguage {
    pub code: String,
    /// In English, such as `Dhivehi`.
    pub name: String,
}

/// The languages Paperless writes notifications in, English first.
async fn test_languages() -> laravel::Result<Vec<TestLanguage>> {
    let languages = Language::query().get().await?;

    Ok(crate::i18n::LANGUAGES
        .iter()
        .map(|(code, _)| TestLanguage {
            code: code.to_string(),
            name: match *code {
                Language::ENGLISH => "English".to_string(),
                code => languages
                    .iter()
                    .find(|language| language.code == code)
                    .map_or_else(|| code.to_string(), |language| language.name.clone()),
            },
        })
        .collect())
}
