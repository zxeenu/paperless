use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{PermissionAssignment, Role, RoleAssignment, TenantUser, User, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Removes someone from the organization. Their roles and direct grants here are deactivated, not
/// deleted, so they come back switched off if the person is added again. Their account, and any
/// other organizations they belong to, are left alone.
#[delete(
    path = "/users/{user}/membership",
    group = Web,
    responses(302, 403, 404, 409),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(500))?;
    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(404);
    }
    if user.id == viewer.id {
        laravel::abort!(409, "You can't remove yourself from the organization.");
    }
    if user.is_platform_admin() {
        laravel::abort!(409, "Platform admins can only be removed on the platform.");
    }
    Role::ensure_not_last_protected_holder(tenant_id, user.id).await?;

    let now = laravel::now().timestamp();
    db::transaction(async |_| {
        RoleAssignment::query()
            .filter(
                RoleAssignment::tenant_id.eq(tenant_id)
                    & RoleAssignment::user_id.eq(user.id)
                    & RoleAssignment::deactivated_at.is_null(),
            )
            .update()
            .deactivated_at(Some(now))
            .deactivated_by_user_id(Some(viewer.id))
            .await?;
        PermissionAssignment::query()
            .filter(
                PermissionAssignment::tenant_id.eq(tenant_id)
                    & PermissionAssignment::user_id.eq(user.id)
                    & PermissionAssignment::deactivated_at.is_null(),
            )
            .update()
            .deactivated_at(Some(now))
            .deactivated_by_user_id(Some(viewer.id))
            .await?;
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user.id))
            .delete()
            .await?;

        Ok(())
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} was removed from the organization.", user.name)),
        )
        .back())
}
