use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::{PermissionOption, permission_options};
use crate::models::{PermissionName, Role, RoleAssignment, RolePermission, RolePolicy, TenantPermission, User};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct RolesPageProps {
    pub title: String,
    pub roles: Vec<RoleListItem>,
    pub permissions: Vec<PermissionOption>,
    /// Whether the viewer may delete roles, which only platform admins can.
    pub can_delete: bool,
    /// Whether the viewer may protect roles and lift their protection, which only platform
    /// admins can.
    pub can_protect: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RoleListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub description: Option<String>,
    pub active: bool,
    /// Can't be changed, deactivated or deleted, such as the Admin role that grants every
    /// permission the organization is allowed.
    pub protected: bool,
    pub permissions: Vec<PermissionName>,
    /// How many users hold the role right now.
    pub member_count: u64,
}

/// The organization's roles, alphabetically, with the permissions each grants.
#[get(path = "/roles", group = Web, props = RolesPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    let roles = Role::query()
        .filter(Role::tenant_id.eq(tenant_id) & Role::deleted_at.is_null())
        .order_by(Role::name.asc())
        .get()
        .await?;
    let role_ids: Vec<uuid::Uuid> = roles.iter().map(|role| role.id).collect();

    let grants = RolePermission::query()
        .filter(
            RolePermission::role_id.is_in(&role_ids)
                & RolePermission::deactivated_at.is_null()
                & RolePermission::deleted_at.is_null(),
        )
        .with(RolePermission::permission)
        .get()
        .await?;

    let now = laravel::now();
    let assignments = RoleAssignment::query()
        .filter(
            RoleAssignment::role_id.is_in(&role_ids)
                & RoleAssignment::deactivated_at.is_null()
                & RoleAssignment::deleted_at.is_null()
                & (RoleAssignment::expires_at.is_null() | RoleAssignment::expires_at.gt(now)),
        )
        .pluck(RoleAssignment::role_id)
        .await?;

    let allowed = TenantPermission::allowed(tenant_id).await?;

    let roles = roles
        .into_iter()
        .map(|role| {
            let granted: Vec<PermissionName> = grants
                .iter()
                .filter(|grant| grant.role_id == role.id)
                .map(|grant| grant.permission.name)
                .collect::<Vec<_>>();

            RoleListItem {
                id: role.id,
                active: role.deactivated_at.is_none(),
                protected: role.protected,
                permissions: PermissionName::ALL
                    .into_iter()
                    .filter(|name| granted.contains(name) && allowed.contains(name))
                    .collect(),
                member_count: assignments.iter().filter(|role_id| **role_id == role.id).count() as u64,
                name: role.name,
                description: role.description,
            }
        })
        .collect();

    Ok(inertia::render(
        "Roles/Index",
        RolesPageProps {
            title: "Roles".to_string(),
            roles,
            permissions: permission_options(tenant_id).await?,
            can_delete: user.can(RolePolicy::delete, ()).await?,
            can_protect: user.can(RolePolicy::protect, ()).await?,
        },
    ))
}
