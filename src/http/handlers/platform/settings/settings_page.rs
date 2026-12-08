use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::dynamic_tenant_config::config_items;
use crate::models::{ConfigItem, DynamicPlatformConfig, PlatformConfigKey, User};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformSettingsPageProps {
    pub title: String,
    /// Every platform-wide setting, with its current value.
    pub configs: Vec<ConfigItem>,
}

/// Settings that apply to the whole platform.
#[get(path = "/platform/settings", group = Platform, props = PlatformSettingsPageProps)]
pub async fn handler(_admin: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Platform/Settings/Index",
        PlatformSettingsPageProps {
            title: "Platform settings".to_string(),
            configs: config_items::<PlatformConfigKey>(&DynamicPlatformConfig::stored().await?),
        },
    ))
}
