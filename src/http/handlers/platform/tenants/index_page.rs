use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::feature::{self, AnyFlag, HasFeatures as _};
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::billing;
use crate::features;
use crate::http::handlers::platform::TenantOption;
use crate::http::handlers::platform::features::{LastChange, latest_changes};
use crate::http::handlers::platform::tenant_logos;
use crate::http::handlers::roles::{PermissionOption, all_permission_options};
use crate::http::invitations::InvitationListItem;
use crate::models::dynamic_tenant_config::tenant_rule_items;
use crate::models::{
    ConfigRuleItem, Language, PlatformConfigRule, RenewalPayment, TaxCategory, TaxRate, TenantConfigRule,
};
use crate::models::{
    Document, FeatureChange, PermissionName, Plan, Role, RoleAssignment, Tenant, TenantPermission, TenantUser, User,
    UserCreationRequest, UserSignatureDocument,
};
use crate::money::Money;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantsQuery {
    /// Matches the organization's name, slug or domain.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantsPageProps {
    pub title: String,
    /// Whether terms can be ended early, to try renewals: locally only.
    pub can_end_terms: bool,
    pub tenants: Vec<PlatformTenantListItem>,
    pub filters: PlatformTenantsQuery,
    /// Every organization, for copying permissions from one that the search may hide.
    pub tenant_options: Vec<TenantOption>,
    /// Every permission, which organizations may be allowed.
    pub permission_options: Vec<PermissionOption>,
    /// The plans an organization may be moved to, Unlimited included.
    pub plan_options: Vec<PlanOption>,
    /// The regions Platform → Taxes has rates for.
    pub tax_regions: Vec<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlanOption {
    pub id: uuid::Uuid,
    pub name: String,
    /// Its price for a term, such as `300.00 MVR`.
    pub price: String,
    /// In the plan's currency, such as `300.00`, to start the amount charged from.
    pub price_plain: String,
    pub private: bool,
}

/// The organization's current term.
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantPlan {
    pub id: uuid::Uuid,
    pub name: String,
    /// Empty on a plan that never ends.
    pub ends_at: Option<String>,
    /// Whether it renews by itself when it ends, and how that's paid.
    pub renews_automatically: bool,
    pub renewal_payment: RenewalPayment,
    /// The price agreed for renewing, such as `450.00`; empty for the plan's price.
    pub renewal_price: Option<String>,
    /// The plan's price, such as `600.00 MVR`, for the renewal form.
    pub price: String,
    /// A plan already scheduled for the next term, which comes before renewing.
    pub next_plan_name: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub slug: String,
    pub domain: String,
    /// Where it's taxed, and as what.
    pub region: String,
    pub tax_category: TaxCategory,
    /// Served on the platform domain, since the organization's own `/organization/logo` isn't.
    pub logo_url: Option<String>,
    pub member_count: u64,
    /// Its invitations waiting to be accepted, soonest to expire first.
    pub invitations: Vec<InvitationListItem>,
    /// Whether it holds documents or signatures, which stop it being deleted.
    pub has_documents: bool,
    /// The permissions the organization's roles and grants may use.
    pub permissions: Vec<PermissionName>,
    /// The organization's roles, alphabetically, for protecting them.
    pub roles: Vec<PlatformTenantRole>,
    /// The features switched per organization, with where this one stands.
    pub features: Vec<PlatformTenantFeature>,
    /// Every organization setting, with the platform's rule for this organization.
    pub configs: Vec<ConfigRuleItem>,
    pub plan: PlatformTenantPlan,
}

/// A feature switched for this organization alone.
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantFeature {
    pub name: String,
    pub label: String,
    pub description: Option<String>,
    pub active: bool,
    pub last_change: Option<LastChange>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformTenantRole {
    pub id: uuid::Uuid,
    pub name: String,
    pub description: Option<String>,
    pub active: bool,
    /// The organization can't change, deactivate or delete it, and someone must always hold it.
    pub protected: bool,
    /// How many users hold the role right now.
    pub holder_count: u64,
}

/// Every organization, alphabetically, with the permissions it is allowed.
#[get(path = "/platform/tenants", group = Platform, props = PlatformTenantsPageProps, query = PlatformTenantsQuery)]
pub async fn handler(
    _admin: Authenticated<User>,
    Query(filters): Query<PlatformTenantsQuery>,
) -> laravel::Result<Page> {
    let search = filters.search.trim();

    let all = Tenant::query().order_by(Tenant::name.asc()).get().await?;
    let tenant_options = all.iter().map(TenantOption::from).collect();

    let needle = search.to_lowercase();
    let tenants: Vec<Tenant> = all
        .into_iter()
        .filter(|tenant| {
            needle.is_empty()
                || [&tenant.name, &tenant.slug, &tenant.domain]
                    .iter()
                    .any(|field| field.to_lowercase().contains(&needle))
        })
        .collect();
    let tenant_ids: Vec<uuid::Uuid> = tenants.iter().map(|tenant| tenant.id).collect();

    let members = TenantUser::query()
        .filter(TenantUser::tenant_id.is_in(&tenant_ids))
        .pluck(TenantUser::tenant_id)
        .await?;
    let mut invitations: HashMap<uuid::Uuid, Vec<InvitationListItem>> = HashMap::new();
    for invitation in UserCreationRequest::open_in_any(&tenant_ids).await? {
        invitations
            .entry(invitation.tenant_id)
            .or_default()
            .push(invitation.into());
    }
    // The platform's page lists every organization.
    let allowances = TenantPermission::unscoped()
        .filter(TenantPermission::tenant_id.is_in(&tenant_ids) & TenantPermission::deleted_at.is_null())
        .with(TenantPermission::permission)
        .get()
        .await?;
    let roles = Role::unscoped()
        .filter(Role::tenant_id.is_in(&tenant_ids) & Role::deleted_at.is_null())
        .order_by(Role::name.asc())
        .get()
        .await?;
    let role_ids: Vec<uuid::Uuid> = roles.iter().map(|role| role.id).collect();
    let now = laravel::now();
    let held = RoleAssignment::unscoped()
        .filter(
            RoleAssignment::role_id.is_in(&role_ids)
                & RoleAssignment::deactivated_at.is_null()
                & RoleAssignment::deleted_at.is_null()
                & (RoleAssignment::expires_at.is_null() | RoleAssignment::expires_at.gt(now)),
        )
        .pluck(RoleAssignment::role_id)
        .await?;
    let mut with_documents = Document::unscoped()
        .filter(Document::tenant_id.is_in(&tenant_ids))
        .pluck(Document::tenant_id)
        .await?;
    with_documents.extend(
        UserSignatureDocument::unscoped()
            .filter(UserSignatureDocument::tenant_id.is_in(&tenant_ids))
            .pluck(UserSignatureDocument::tenant_id)
            .await?,
    );

    let mut features_by_tenant = organization_features(&tenants).await?;
    let platform_rules = PlatformConfigRule::all().await?;
    let languages = Language::query().get().await?;
    let tenant_rules = TenantConfigRule::unscoped()
        .filter(TenantConfigRule::tenant_id.is_in(&tenant_ids))
        .get()
        .await?;

    let plans = Plan::query().order_by(Plan::price_minor.asc()).get().await?;
    let mut terms = HashMap::new();
    for tenant in &tenants {
        let term = billing::current_term(tenant.id).await?;
        let name = plans
            .iter()
            .find(|plan| plan.id == term.plan_id)
            .map(|plan| plan.name.clone())
            .unwrap_or_default();
        let price = plans
            .iter()
            .find(|plan| plan.id == term.plan_id)
            .map(|plan| plan.price().to_string())
            .unwrap_or_default();
        let next_plan_name = term
            .next_plan_id
            .and_then(|id| plans.iter().find(|plan| plan.id == id))
            .map(|plan| plan.name.clone());
        terms.insert(
            tenant.id,
            PlatformTenantPlan {
                id: term.plan_id,
                name,
                ends_at: term.ends_at.map(|at| at.to_string()),
                renews_automatically: term.renews_automatically,
                renewal_payment: term.renewal_payment,
                renewal_price: term
                    .renewal_price_minor
                    .map(|minor| Money::new(minor, term.currency).plain()),
                price,
                next_plan_name,
            },
        );
    }

    let tenants = tenants
        .into_iter()
        .map(|tenant| {
            let allowed: Vec<PermissionName> = allowances
                .iter()
                .filter(|allowance| allowance.tenant_id == tenant.id)
                .map(|allowance| allowance.permission.name)
                .collect();

            PlatformTenantListItem {
                id: tenant.id,
                logo_url: tenant
                    .logo_document_id
                    .map(|document_id| format!("{}?v={document_id}", tenant_logos::show_action::path(&tenant))),
                member_count: members.iter().filter(|tenant_id| **tenant_id == tenant.id).count() as u64,
                invitations: invitations.remove(&tenant.id).unwrap_or_default(),
                has_documents: with_documents.contains(&tenant.id),
                permissions: PermissionName::ALL
                    .into_iter()
                    .filter(|name| allowed.contains(name))
                    .collect(),
                roles: roles
                    .iter()
                    .filter(|role| role.tenant_id == tenant.id)
                    .map(|role| PlatformTenantRole {
                        id: role.id,
                        name: role.name.clone(),
                        description: role.description.clone(),
                        active: role.deactivated_at.is_none(),
                        protected: role.protected,
                        holder_count: held.iter().filter(|role_id| **role_id == role.id).count() as u64,
                    })
                    .collect(),
                features: features_by_tenant.remove(&tenant.id).unwrap_or_default(),
                configs: tenant_rule_items(
                    &platform_rules,
                    &tenant_rules
                        .iter()
                        .filter(|rule| rule.tenant_id == tenant.id)
                        .cloned()
                        .collect::<Vec<_>>(),
                    &languages,
                ),
                plan: terms.remove(&tenant.id).expect("every organization has a term"),
                name: tenant.name,
                slug: tenant.slug,
                domain: tenant.domain,
                region: tenant.region,
                tax_category: tenant.tax_category,
            }
        })
        .collect();

    let mut tax_regions = TaxRate::query().pluck(TaxRate::region).await?;
    tax_regions.sort();
    tax_regions.dedup();

    Ok(inertia::render(
        "Platform/Tenants/Index",
        PlatformTenantsPageProps {
            title: "Organizations".to_string(),
            can_end_terms: crate::http::handlers::platform::tenant_term_ends::allowed(),
            tax_regions,
            tenants,
            filters,
            tenant_options,
            permission_options: all_permission_options(),
            plan_options: plans
                .into_iter()
                .filter(|plan| plan.archived_at.is_none())
                .map(|plan| PlanOption {
                    price: plan.price().to_string(),
                    price_plain: plan.price().plain(),
                    private: plan.private,
                    id: plan.id,
                    name: plan.name,
                })
                .collect(),
        },
    ))
}

/// Each organization's per-organization features: whether it's on, and who last switched it.
async fn organization_features(tenants: &[Tenant]) -> laravel::Result<HashMap<uuid::Uuid, Vec<PlatformTenantFeature>>> {
    let flags: Vec<AnyFlag> = feature::defined()
        .filter(|flag| flag.is_for::<Tenant>() && !flag.is_rich())
        .collect();
    if flags.is_empty() {
        return Ok(HashMap::new());
    }

    let tenant_ids: Vec<uuid::Uuid> = tenants.iter().map(|tenant| tenant.id).collect();
    let changes = FeatureChange::query()
        .filter(FeatureChange::tenant_id.is_in(&tenant_ids))
        .with(FeatureChange::changed_by)
        .order_by(FeatureChange::created_at.desc())
        .get()
        .await?;
    let last_changes = latest_changes(&changes);

    let mut by_tenant = HashMap::new();
    for tenant in tenants {
        let mut states = Vec::new();
        for flag in &flags {
            let about = features::about(flag.name());
            states.push(PlatformTenantFeature {
                name: flag.name().to_string(),
                label: about.label,
                description: about.description.map(str::to_string),
                active: tenant.features().active(flag.clone()).await?,
                last_change: last_changes.get(&(flag.name().to_string(), Some(tenant.id))).cloned(),
            });
        }
        by_tenant.insert(tenant.id, states);
    }

    Ok(by_tenant)
}
