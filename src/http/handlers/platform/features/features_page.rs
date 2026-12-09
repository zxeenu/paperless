use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::feature::{self, AnyFlag, Global, HasFeatures as _};
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::features;
use crate::http::handlers::platform::TenantOption;
use crate::models::{FeatureChange, Tenant, User};

/// Recent switches shown under the features.
const RECENT_CHANGES: u64 = 20;

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformFeaturesPageProps {
    pub title: String,
    /// Features with one value for the whole platform.
    pub app_wide: Vec<AppWideFeature>,
    /// Features switched for each organization on its own.
    pub per_organization: Vec<OrganizationFeature>,
    /// The latest switches, newest first.
    pub recent_changes: Vec<FeatureChangeEntry>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct AppWideFeature {
    pub name: String,
    pub label: String,
    pub description: Option<String>,
    pub active: bool,
    pub last_change: Option<LastChange>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationFeature {
    pub name: String,
    pub label: String,
    pub description: Option<String>,
    pub organizations: Vec<OrganizationFeatureState>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationFeatureState {
    pub tenant: TenantOption,
    pub active: bool,
    pub last_change: Option<LastChange>,
}

/// Who last switched a feature, and when.
#[derive(Clone, Serialize, schemars::JsonSchema)]
pub struct LastChange {
    /// `None` when switched from the console.
    pub by_name: Option<String>,
    pub at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FeatureChangeEntry {
    pub id: uuid::Uuid,
    pub feature_label: String,
    /// The organization, for a per-organization feature.
    pub organization_name: Option<String>,
    pub active: bool,
    pub by_name: Option<String>,
    pub at: String,
}

/// Every feature flag, where each stands and who last switched it.
#[get(path = "/platform/features", group = Platform, props = PlatformFeaturesPageProps)]
pub async fn handler(_admin: Authenticated<User>) -> laravel::Result<Page> {
    let changes = FeatureChange::query()
        .with(FeatureChange::tenant)
        .with(FeatureChange::changed_by)
        .order_by(FeatureChange::created_at.desc())
        .get()
        .await?;

    let last_changes = super::latest_changes(&changes);
    let last_change =
        |name: &str, tenant_id: Option<uuid::Uuid>| last_changes.get(&(name.to_string(), tenant_id)).cloned();

    let switchable: Vec<AnyFlag> = feature::defined().filter(|flag| !flag.is_rich()).collect();
    let tenants = Tenant::query().order_by(Tenant::name.asc()).get().await?;

    let mut app_wide = Vec::new();
    for flag in switchable.iter().filter(|flag| flag.is_for::<Global>()) {
        let about = features::about(flag.name());
        app_wide.push(AppWideFeature {
            name: flag.name().to_string(),
            label: about.label,
            description: about.description.map(str::to_string),
            active: feature::active(flag.clone()).await?,
            last_change: last_change(flag.name(), None),
        });
    }

    let mut per_organization = Vec::new();
    for flag in switchable.iter().filter(|flag| flag.is_for::<Tenant>()) {
        let about = features::about(flag.name());
        let mut organizations = Vec::new();
        for tenant in &tenants {
            organizations.push(OrganizationFeatureState {
                tenant: TenantOption::from(tenant),
                active: tenant.features().active(flag.clone()).await?,
                last_change: last_change(flag.name(), Some(tenant.id)),
            });
        }
        per_organization.push(OrganizationFeature {
            name: flag.name().to_string(),
            label: about.label,
            description: about.description.map(str::to_string),
            organizations,
        });
    }

    let recent_changes = changes
        .iter()
        .take(RECENT_CHANGES as usize)
        .map(|change| FeatureChangeEntry {
            id: change.id,
            feature_label: features::about(&change.feature).label,
            organization_name: change.tenant.as_ref().map(|tenant| tenant.name.clone()),
            active: change.active,
            by_name: change.changed_by.as_ref().map(|user| user.name.clone()),
            at: change.created_at.to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Platform/Features/Index",
        PlatformFeaturesPageProps {
            title: "Features".to_string(),
            app_wide,
            per_organization,
            recent_changes,
        },
    ))
}
