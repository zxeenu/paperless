//! A member's roles and direct permissions in one tenant, shared by the tenant's access page and
//! the platform admin's user page.

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::http::handlers::roles::{PermissionOption, permission_options};
use crate::messages::Message;
use crate::models::user_log::change;
use crate::models::{
    GrantStatus, Permission, PermissionAssignment, PermissionName, Role, RoleAssignment, TenantPermission, User,
    UserLog,
};
use crate::two_factor;

/// Changes a role assignment or direct grant, as the access screens send it.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateGrantRequest {
    /// When it lapses; `None` keeps it until it is deactivated.
    #[schemars(with = "Option<String>")]
    pub expires_at: Option<Timestamp>,
    pub active: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TenantAccess {
    /// Every permission the user holds right now, through roles or directly.
    pub held: Vec<PermissionName>,
    /// Whether a permission that needs two-factor sign-in would send them to set it up first:
    /// they don't have it, and aren't exempt.
    pub would_set_up_two_factor: bool,
    pub roles: Vec<RoleAssignmentItem>,
    pub permissions: Vec<PermissionAssignmentItem>,
    /// The tenant's roles, which can be assigned.
    pub role_options: Vec<RoleOption>,
    /// The permissions the tenant is allowed, which can be granted directly.
    pub permission_options: Vec<PermissionOption>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RoleAssignmentItem {
    pub id: uuid::Uuid,
    pub role_id: uuid::Uuid,
    pub role_name: String,
    /// A deactivated role grants nothing, even to users who still hold it.
    pub role_active: bool,
    pub status: GrantStatus,
    pub expires_at: Option<String>,
    pub assigned_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PermissionAssignmentItem {
    pub id: uuid::Uuid,
    pub permission: PermissionName,
    pub label: String,
    pub status: GrantStatus,
    pub expires_at: Option<String>,
    pub granted_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RoleOption {
    pub id: uuid::Uuid,
    pub name: String,
    pub active: bool,
    /// Whether it grants a permission whose holders must sign in with two-factor.
    pub requires_two_factor: bool,
}

pub async fn tenant_access(tenant_id: uuid::Uuid, user: &User) -> laravel::Result<TenantAccess> {
    let roles = RoleAssignment::query()
        .filter(
            RoleAssignment::tenant_id.eq(tenant_id)
                & RoleAssignment::user_id.eq(user.id)
                & RoleAssignment::deleted_at.is_null(),
        )
        .with(RoleAssignment::role)
        .order_by(RoleAssignment::created_at.asc())
        .get()
        .await?
        .into_iter()
        .filter(|assignment| assignment.role.deleted_at.is_none())
        .map(|assignment| RoleAssignmentItem {
            id: assignment.id,
            role_id: assignment.role_id,
            role_name: assignment.role.name.clone(),
            role_active: assignment.role.deactivated_at.is_none(),
            status: GrantStatus::of(assignment.deactivated_at.as_ref(), assignment.expires_at.as_ref()),
            expires_at: assignment.expires_at.as_ref().map(ToString::to_string),
            assigned_at: assignment.created_at.to_string(),
        })
        .collect();

    let allowed = TenantPermission::allowed(tenant_id).await?;
    let permissions = PermissionAssignment::query()
        .filter(
            PermissionAssignment::tenant_id.eq(tenant_id)
                & PermissionAssignment::user_id.eq(user.id)
                & PermissionAssignment::deleted_at.is_null(),
        )
        .with(PermissionAssignment::permission)
        .order_by(PermissionAssignment::created_at.asc())
        .get()
        .await?
        .into_iter()
        .map(|grant| PermissionAssignmentItem {
            id: grant.id,
            permission: grant.permission.name,
            label: grant.permission.name.label().to_string(),
            status: GrantStatus::of(grant.deactivated_at.as_ref(), grant.expires_at.as_ref())
                .unless_disallowed(allowed.contains(&grant.permission.name)),
            expires_at: grant.expires_at.as_ref().map(ToString::to_string),
            granted_at: grant.created_at.to_string(),
        })
        .collect();

    let mut role_options = Vec::new();
    for role in Role::query()
        .filter(Role::tenant_id.eq(tenant_id) & Role::deleted_at.is_null())
        .order_by(Role::name.asc())
        .get()
        .await?
    {
        role_options.push(RoleOption {
            id: role.id,
            active: role.deactivated_at.is_none(),
            requires_two_factor: privileged(&role.granted_permissions().await?),
            name: role.name,
        });
    }

    Ok(TenantAccess {
        would_set_up_two_factor: would_set_up_two_factor(user).await?,
        held: user.held_permissions(tenant_id).await?,
        roles,
        permissions,
        role_options,
        permission_options: permission_options(tenant_id).await?,
    })
}

fn privileged(permissions: &[PermissionName]) -> bool {
    permissions
        .iter()
        .any(|permission| two_factor::PRIVILEGED.contains(permission))
}

async fn would_set_up_two_factor(user: &User) -> laravel::Result<bool> {
    Ok(!user.has_two_factor() && !two_factor::is_exempt(user).await?)
}

/// The message after giving `user` access to `permissions`: `granted`, and a warning when one of
/// them needs two-factor sign-in they'll be asked to set up before they can carry on.
pub async fn granted_message(granted: String, user: &User, permissions: &[PermissionName]) -> laravel::Result<Message> {
    if privileged(permissions) && would_set_up_two_factor(user).await? {
        return Ok(Message::warning(format!(
            "{granted} {} doesn't have two-factor sign-in yet, so they'll be asked to set it up before they can carry on.",
            user.name
        )));
    }

    Ok(Message::info(granted))
}

/// Gives the user one of the tenant's roles. Returns the role.
pub async fn assign_role(
    tenant_id: uuid::Uuid,
    user_id: uuid::Uuid,
    role_id: uuid::Uuid,
    expires_at: Option<Timestamp>,
    by_user_id: uuid::Uuid,
) -> laravel::Result<Role> {
    ensure_expiry_ahead(expires_at.as_ref(), None)?;

    let role = Role::query()
        .filter(Role::id.eq(role_id) & Role::tenant_id.eq(tenant_id) & Role::deleted_at.is_null())
        .first()
        .await?;
    let Some(role) = role else {
        return Err(invalid("role_id", "Choose one of the organization's roles."));
    };

    let already = RoleAssignment::query()
        .filter(
            RoleAssignment::role_id.eq(role.id)
                & RoleAssignment::user_id.eq(user_id)
                & RoleAssignment::deleted_at.is_null(),
        )
        .exists()
        .await?;
    if already {
        return Err(invalid(
            "role_id",
            "They already have this role; change its expiry or reactivate it instead.",
        ));
    }

    create!(RoleAssignment {
        tenant_id: tenant_id,
        role_id: role.id,
        user_id: user_id,
        expires_at: expires_at,
    })
    .await?;
    UserLog::record(
        user_id,
        Some(tenant_id),
        Some(by_user_id),
        "role.assigned",
        Some(serde_json::json!({ "role": role.name, "expires_at": expires_at.map(|at| at.to_string()) })),
    )
    .await?;

    Ok(role)
}

/// Grants the user a permission in the tenant directly, outside any role.
pub async fn grant_permission(
    tenant_id: uuid::Uuid,
    user_id: uuid::Uuid,
    name: PermissionName,
    expires_at: Option<Timestamp>,
    by_user_id: uuid::Uuid,
) -> laravel::Result<()> {
    ensure_expiry_ahead(expires_at.as_ref(), None)?;

    if !TenantPermission::allowed(tenant_id).await?.contains(&name) {
        return Err(invalid(
            "permission",
            "This organization isn't allowed this permission.",
        ));
    }

    let permission = Permission::query()
        .filter(Permission::name.eq(name))
        .first()
        .await?
        .ok_or_else(|| {
            laravel::abort_with(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Permissions aren't seeded; run `db:seed permissions`.",
            )
        })?;

    let already = PermissionAssignment::query()
        .filter(
            PermissionAssignment::tenant_id.eq(tenant_id)
                & PermissionAssignment::user_id.eq(user_id)
                & PermissionAssignment::permission_id.eq(permission.id)
                & PermissionAssignment::deleted_at.is_null(),
        )
        .exists()
        .await?;
    if already {
        return Err(invalid(
            "permission",
            "They already have this permission directly; change its expiry or reactivate it instead.",
        ));
    }

    create!(PermissionAssignment {
        tenant_id: tenant_id,
        user_id: user_id,
        permission_id: permission.id,
        expires_at: expires_at,
    })
    .await?;
    UserLog::record(
        user_id,
        Some(tenant_id),
        Some(by_user_id),
        "permission.granted",
        Some(serde_json::json!({ "permission": name, "expires_at": expires_at.map(|at| at.to_string()) })),
    )
    .await?;

    Ok(())
}

pub async fn update_role_assignment(
    assignment: &mut RoleAssignment,
    request: &UpdateGrantRequest,
    by_user_id: uuid::Uuid,
) -> laravel::Result<()> {
    if assignment.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    ensure_expiry_ahead(request.expires_at.as_ref(), assignment.expires_at.as_ref())?;
    // An expiry on the last holder is a lockout that just hasn't happened yet.
    if assignment.deactivated_at.is_none() && (!request.active || request.expires_at.is_some()) {
        ensure_role_still_held(assignment).await?;
    }

    let (deactivated_at, deactivated_by_user_id) = deactivation(
        request.active,
        assignment.deactivated_at,
        assignment.deactivated_by_user_id,
        by_user_id,
    );

    let changes = grant_changes(
        (assignment.expires_at, assignment.deactivated_at.is_none()),
        (request.expires_at, request.active),
    );
    assignment
        .update()
        .expires_at(request.expires_at)
        .deactivated_at(deactivated_at)
        .deactivated_by_user_id(deactivated_by_user_id)
        .await?;
    if let Some(changes) = changes {
        let role = Role::find_or_fail(assignment.role_id).await?;
        UserLog::record(
            assignment.user_id,
            Some(assignment.tenant_id),
            Some(by_user_id),
            "role.updated",
            Some(serde_json::json!({ "role": role.name, "changes": changes })),
        )
        .await?;
    }

    Ok(())
}

pub async fn update_permission_assignment(
    grant: &mut PermissionAssignment,
    request: &UpdateGrantRequest,
    by_user_id: uuid::Uuid,
) -> laravel::Result<()> {
    if grant.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    ensure_expiry_ahead(request.expires_at.as_ref(), grant.expires_at.as_ref())?;

    let (deactivated_at, deactivated_by_user_id) = deactivation(
        request.active,
        grant.deactivated_at,
        grant.deactivated_by_user_id,
        by_user_id,
    );

    let changes = grant_changes(
        (grant.expires_at, grant.deactivated_at.is_none()),
        (request.expires_at, request.active),
    );
    grant
        .update()
        .expires_at(request.expires_at)
        .deactivated_at(deactivated_at)
        .deactivated_by_user_id(deactivated_by_user_id)
        .await?;
    if let Some(changes) = changes {
        UserLog::record(
            grant.user_id,
            Some(grant.tenant_id),
            Some(by_user_id),
            "permission.updated",
            Some(serde_json::json!({ "permission": permission_name(grant).await?, "changes": changes })),
        )
        .await?;
    }

    Ok(())
}

pub async fn delete_role_assignment(assignment: &mut RoleAssignment, by_user_id: uuid::Uuid) -> laravel::Result<()> {
    if assignment.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    if assignment.deactivated_at.is_none() {
        ensure_role_still_held(assignment).await?;
    }

    assignment
        .update()
        .deleted_at(Some(laravel::now().timestamp()))
        .deleted_by_user_id(Some(by_user_id))
        .await?;
    let role = Role::find_or_fail(assignment.role_id).await?;
    UserLog::record(
        assignment.user_id,
        Some(assignment.tenant_id),
        Some(by_user_id),
        "role.deleted",
        Some(serde_json::json!({ "role": role.name })),
    )
    .await?;

    Ok(())
}

pub async fn delete_permission_assignment(
    grant: &mut PermissionAssignment,
    by_user_id: uuid::Uuid,
) -> laravel::Result<()> {
    if grant.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    grant
        .update()
        .deleted_at(Some(laravel::now().timestamp()))
        .deleted_by_user_id(Some(by_user_id))
        .await?;
    UserLog::record(
        grant.user_id,
        Some(grant.tenant_id),
        Some(by_user_id),
        "permission.deleted",
        Some(serde_json::json!({ "permission": permission_name(grant).await? })),
    )
    .await?;

    Ok(())
}

/// What an update changes about a role assignment or grant, for its user log entry: its expiry and
/// whether it's active, each as it was and will be.
fn grant_changes(
    (expires_at, active): (Option<Timestamp>, bool),
    (new_expires_at, new_active): (Option<Timestamp>, bool),
) -> Option<serde_json::Value> {
    let mut changes = serde_json::Map::new();
    let shown = |at: Option<Timestamp>| at.map(|at| at.to_string());
    if let Some(changed) = change(&shown(expires_at), &shown(new_expires_at)) {
        changes.insert("expires_at".to_string(), changed);
    }
    if let Some(changed) = change(&active, &new_active) {
        changes.insert("active".to_string(), changed);
    }

    (!changes.is_empty()).then_some(serde_json::Value::Object(changes))
}

async fn permission_name(grant: &PermissionAssignment) -> laravel::Result<PermissionName> {
    Ok(Permission::find_or_fail(grant.permission_id).await?.name)
}

/// A new expiry must lie ahead; an unchanged one may already have passed.
fn ensure_expiry_ahead(expires_at: Option<&Timestamp>, current: Option<&Timestamp>) -> laravel::Result<()> {
    match expires_at {
        Some(expires_at) if Some(expires_at) != current && *expires_at <= laravel::now().timestamp() => {
            Err(invalid("expires_at", "The expiry must be in the future."))
        }
        _ => Ok(()),
    }
}

/// The deactivation columns after setting `active`: keeps an existing deactivation, records a new
/// one as `by_user_id`'s, and clears it on reactivation.
fn deactivation(
    active: bool,
    deactivated_at: Option<Timestamp>,
    deactivated_by_user_id: Option<uuid::Uuid>,
    by_user_id: uuid::Uuid,
) -> (Option<Timestamp>, Option<uuid::Uuid>) {
    match (active, deactivated_at) {
        (true, _) => (None, None),
        (false, None) => (Some(laravel::now().timestamp()), Some(by_user_id)),
        (false, Some(deactivated_at)) => (Some(deactivated_at), deactivated_by_user_id),
    }
}

fn invalid(field: &str, message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// Taking a protected role from its last holder would lock the organization out.
async fn ensure_role_still_held(assignment: &RoleAssignment) -> laravel::Result<()> {
    Role::find_or_fail(assignment.role_id)
        .await?
        .ensure_held_without(assignment.user_id)
        .await
}
