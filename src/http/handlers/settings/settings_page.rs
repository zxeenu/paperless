use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::notifications::{NotificationSettingItem, SettingsLevel, setting_items};
use crate::models::{NotificationSettings, User};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct SettingsPageProps {
    pub title: String,
    /// Which notifications the person gets in this organization, and which they can change.
    pub notifications: Vec<NotificationSettingItem>,
}

/// Account and notification preferences. The account sections are placeholders: nothing there is saved yet.
#[get(path = "/settings", group = Web, props = SettingsPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    let notifications = match current_tenant_id() {
        Some(tenant_id) => setting_items(
            &NotificationSettings::load(Some(tenant_id), &[user.id]).await?,
            SettingsLevel::Member(user.id),
        ),
        None => Vec::new(),
    };

    Ok(inertia::render(
        "Settings/Index",
        SettingsPageProps {
            title: "Settings".to_string(),
            notifications,
        },
    ))
}
