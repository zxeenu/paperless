use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::platform::TenantOption;
use crate::models::dynamic_tenant_config::{config_items, platform_rule_items};
use crate::models::{
    ConfigItem, ConfigKey, ConfigKeyDefinition, ConfigRuleItem, DynamicPlatformConfig, DynamicTenantConfig, Language,
    PlatformConfigKey, PlatformConfigRule, ResolvedConfig, RuleSetting, Tenant, TenantConfigRule, User,
};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformSettingsPageProps {
    pub title: String,
    /// Every platform-wide setting, with its current value.
    pub configs: Vec<ConfigItem>,
    /// Every organization setting, with the platform's rule for every organization.
    pub organization_configs: Vec<ConfigRuleItem>,
    /// Every organization setting as it stands in each organization, in the same order.
    pub across_organizations: Vec<ConfigAcrossOrganizations>,
}

/// One organization setting in every organization.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ConfigAcrossOrganizations {
    pub key: String,
    pub organizations: Vec<OrganizationConfigState>,
}

/// One organization setting in one organization.
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationConfigState {
    pub tenant: TenantOption,
    /// The value that applies there, what decided it, and what the organization may do with it.
    pub resolved: ResolvedConfig,
    /// The platform's rule for this organization, if it set one.
    pub rule: Option<RuleSetting>,
}

/// Settings that apply to the whole platform, and the platform's rules for organization settings,
/// for every organization and for each one.
#[get(path = "/platform/settings", group = Platform, props = PlatformSettingsPageProps)]
pub async fn handler(_admin: Authenticated<User>) -> laravel::Result<Page> {
    let platform_rules = PlatformConfigRule::all().await?;
    let tenants = Tenant::query().order_by(Tenant::name.asc()).get().await?;
    let tenant_ids: Vec<_> = tenants.iter().map(|tenant| tenant.id).collect();
    // The platform's page shows every organization's rules.
    let tenant_rules = TenantConfigRule::unscoped()
        .filter(TenantConfigRule::tenant_id.is_in(&tenant_ids))
        .get()
        .await?;
    // The platform's page shows every organization's settings.
    let own = DynamicTenantConfig::unscoped()
        .filter(DynamicTenantConfig::tenant_id.is_in(&tenant_ids))
        .get()
        .await?;

    let across_organizations = ConfigKey::ALL
        .iter()
        .map(|&key| ConfigAcrossOrganizations {
            key: key.name().to_string(),
            organizations: tenants
                .iter()
                .map(|tenant| OrganizationConfigState {
                    tenant: TenantOption::from(tenant),
                    resolved: DynamicTenantConfig::resolved_from(tenant.id, key, &platform_rules, &tenant_rules, &own),
                    rule: DynamicTenantConfig::rule_for(tenant.id, key, &tenant_rules),
                })
                .collect(),
        })
        .collect();

    Ok(inertia::render(
        "Platform/Settings/Index",
        PlatformSettingsPageProps {
            title: "Platform settings".to_string(),
            configs: config_items::<PlatformConfigKey>(&DynamicPlatformConfig::stored().await?),
            organization_configs: platform_rule_items(&platform_rules, &Language::query().get().await?),
            across_organizations,
        },
    ))
}
