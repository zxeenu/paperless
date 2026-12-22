pub mod destroy_action;
pub mod roles_page;
pub mod store_action;
pub mod update_action;

use laravel::db::sqlx::types::uuid;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{PermissionName, Role, TenantPermission};

/// A role's name and the permissions it grants, as the role form sends them.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct SaveRoleRequest {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(255))]
    pub description: Option<String>,
    #[serde(default)]
    #[validate(distinct)]
    pub permissions: Vec<PermissionName>,
    /// Deactivates or reactivates the role when updating it; ignored when creating one.
    pub active: Option<bool>,
}

impl SaveRoleRequest {
    pub(crate) fn description(&self) -> Option<String> {
        self.description
            .clone()
            .filter(|description| !description.trim().is_empty())
    }
}

/// A permission as forms offer it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct PermissionOption {
    pub name: PermissionName,
    pub label: String,
    pub description: String,
    /// Whether holding it means signing in with two-factor (`two_factor::PRIVILEGED`).
    pub requires_two_factor: bool,
}

impl From<PermissionName> for PermissionOption {
    fn from(name: PermissionName) -> Self {
        PermissionOption {
            name,
            label: name.label().to_string(),
            description: name.description().to_string(),
            requires_two_factor: crate::two_factor::PRIVILEGED.contains(&name),
        }
    }
}

/// The permissions the organization may use, as forms offer them.
pub async fn permission_options(tenant_id: uuid::Uuid) -> laravel::Result<Vec<PermissionOption>> {
    Ok(TenantPermission::allowed(tenant_id)
        .await?
        .into_iter()
        .map(PermissionOption::from)
        .collect())
}

/// Every permission, as forms offer them.
pub fn all_permission_options() -> Vec<PermissionOption> {
    PermissionName::ALL.into_iter().map(PermissionOption::from).collect()
}

/// Roles may only grant permissions the organization is allowed; returns those it's allowed.
pub(crate) async fn ensure_allowed(
    tenant_id: uuid::Uuid,
    names: &[PermissionName],
) -> laravel::Result<Vec<PermissionName>> {
    let allowed = TenantPermission::allowed(tenant_id).await?;

    if names.iter().any(|name| !allowed.contains(name)) {
        invalid!("permissions" => crate::tr!("users.thisOrganizationIsntAllowed"));
    }

    Ok(allowed)
}

/// Role names are unique among the tenant's roles that haven't been deleted.
pub(crate) async fn ensure_name_is_free(
    tenant_id: uuid::Uuid,
    name: &str,
    except: Option<uuid::Uuid>,
) -> laravel::Result<()> {
    let taken = Role::scoped(tenant_id)
        .filter(Role::name.eq(name) & Role::deleted_at.is_null())
        .filter(except.map(|id| Role::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!("name" => crate::tr!("users.anotherRoleAlreadyHas"));
    }

    Ok(())
}
