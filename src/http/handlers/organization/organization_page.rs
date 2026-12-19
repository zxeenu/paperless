use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::feature::HasFeatures as _;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::alerts::{OrganizationAlert, organization_alerts};
use crate::features;
use crate::http::handlers::roles::{PermissionOption, permission_options};
use crate::models::{
    AliasField, Document, DocumentKind, DocumentWorkflow, DynamicTenantConfig, Language, PermissionName,
    RecallApprovalPolicy, RecallApprovalScope, Role, Tenant, TenantAlias, TenantConfigItem, TenantPolicy, TenantUser,
    User, WorkflowStatus,
};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationPageProps {
    pub title: String,
    pub organization: OrganizationDetails,
    /// Problems the viewer may fix.
    pub alerts: Vec<OrganizationAlert>,
    pub stats: OrganizationStats,
    /// The permissions this organization's roles and grants may use, set by platform admins.
    pub allowed_permissions: Vec<PermissionOption>,
    /// Every setting the organization may change, with its current value.
    /// Each setting's value, which level set it, and whether the organization may change it.
    pub configs: Vec<TenantConfigItem>,
    pub recall_approval: RecallApproval,
    /// Every timezone the organization may choose, by IANA name.
    pub timezones: Vec<String>,
    /// The organization's name in each language it uses besides English.
    pub aliases: Vec<AliasField>,
    /// Whether audit trails can be in other languages: off while the platform has turned the
    /// typeset trail off for the organization, which then gets English trails whatever it chooses.
    pub audit_trail_languages_available: bool,
}

/// Whose recalls need approval, and who could be chosen.
#[derive(Serialize, schemars::JsonSchema)]
pub struct RecallApproval {
    pub scope: RecallApprovalScope,
    pub user_ids: Vec<uuid::Uuid>,
    pub members: Vec<RecallApprovalCandidate>,
    /// How many members may decide recall requests. With approval on and nobody here, recalls
    /// can't be asked for.
    pub decider_count: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecallApprovalCandidate {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationDetails {
    pub name: String,
    pub slug: String,
    pub domain: String,
    pub logo_url: Option<String>,
    /// An IANA name, such as `Indian/Maldives`.
    pub timezone: String,
    pub created_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationStats {
    pub members: u64,
    /// Documents in use: not deactivated or deleted. Signatures and logos aren't counted.
    pub documents: u64,
    /// Workflows still running: started and not yet finished.
    pub workflows_in_progress: u64,
    pub workflows_approved: u64,
    /// Roles that aren't deactivated or deleted.
    pub active_roles: u64,
}

/// The current organization's details, logo and figures, for the people who manage it.
#[get(path = "/organization", group = Web, props = OrganizationPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;
    let audit_trail_languages_available = tenant.features().active(features::typst_audit_trail).await?;

    let workflows = || DocumentWorkflow::scoped(tenant_id).filter(DocumentWorkflow::deleted_at.is_null());

    let stats = OrganizationStats {
        members: TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id))
            .count()
            .await?,
        documents: Document::scoped(tenant_id)
            .filter(
                Document::kind.eq(DocumentKind::Document)
                    & Document::deactivated_at.is_null()
                    & Document::deleted_at.is_null(),
            )
            .count()
            .await?,
        workflows_in_progress: workflows()
            .filter(DocumentWorkflow::status.is_in([WorkflowStatus::Pending, WorkflowStatus::RecallPending]))
            .count()
            .await?,
        workflows_approved: workflows()
            .filter(DocumentWorkflow::status.eq(WorkflowStatus::Approved))
            .count()
            .await?,
        active_roles: Role::scoped(tenant_id)
            .filter(Role::deactivated_at.is_null() & Role::deleted_at.is_null())
            .count()
            .await?,
    };

    Ok(inertia::render(
        "Organization/Show",
        OrganizationPageProps {
            title: "Organization".to_string(),
            organization: OrganizationDetails {
                logo_url: tenant.logo_url(),
                timezone: tenant.timezone.clone(),
                created_at: tenant.created_at.to_string(),
                name: tenant.name,
                slug: tenant.slug,
                domain: tenant.domain,
            },
            alerts: organization_alerts(tenant_id, &user).await?,
            stats,
            allowed_permissions: permission_options(tenant_id).await?,
            configs: DynamicTenantConfig::items(tenant_id).await?,
            recall_approval: recall_approval(tenant_id).await?,
            timezones: Tenant::timezones(),
            aliases: AliasField::list(
                &Language::of_organization(tenant_id).await?,
                &TenantAlias::of(tenant_id).await?,
            ),
            audit_trail_languages_available,
        },
    ))
}

async fn recall_approval(tenant_id: uuid::Uuid) -> laravel::Result<RecallApproval> {
    let (scope, user_ids) = RecallApprovalPolicy::of(tenant_id).await?;
    let member_ids = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id))
        .pluck(TenantUser::user_id)
        .await?;
    let users = User::query()
        .filter(User::id.is_in(&member_ids))
        .order_by(User::name.asc())
        .get()
        .await?;

    let mut decider_count = 0;
    for user in &users {
        if !user.is_disabled() && user.has_permission(tenant_id, PermissionName::DecideRecalls).await? {
            decider_count += 1;
        }
    }

    Ok(RecallApproval {
        scope,
        user_ids,
        decider_count,
        members: users
            .into_iter()
            .map(|user| RecallApprovalCandidate {
                id: user.id,
                name: user.name,
                email: user.email,
            })
            .collect(),
    })
}
