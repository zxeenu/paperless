use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::{SaveRoleRequest, ensure_allowed, ensure_name_is_free};
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, RolePolicy, TenantPermission, User};

/// Renames a role, changes the permissions it grants, or deactivates or reactivates it.
#[patch(
    path = "/roles/{role}",
    group = Web,
    body = SaveRoleRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Role>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut role): Bound<Role>,
    request: ValidRequest<SaveRoleRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(RolePolicy::manage, ()).await?;

    if role.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    role.ensure_unprotected()?;

    let name = request.name.trim().to_string();
    ensure_name_is_free(role.tenant_id, &name, Some(role.id)).await?;
    ensure_allowed(role.tenant_id, &request.permissions).await?;

    let (deactivated_at, deactivated_by_user_id) = match (request.active, role.deactivated_at) {
        (Some(false), None) => (Some(laravel::now().timestamp()), Some(user.id)),
        (Some(true), _) => (None, None),
        (_, deactivated_at) => (deactivated_at, role.deactivated_by_user_id),
    };

    role.update()
        .name(name)
        .description(
            request
                .description
                .clone()
                .filter(|description| !description.trim().is_empty()),
        )
        .deactivated_at(deactivated_at)
        .deactivated_by_user_id(deactivated_by_user_id)
        .await?;

    // The form only offers permissions the organization is allowed, so grants of ones it has lost
    // are kept for when they're allowed again.
    let allowed = TenantPermission::allowed(role.tenant_id).await?;
    let mut permissions = request.permissions.clone();
    permissions.extend(
        role.granted_permissions()
            .await?
            .into_iter()
            .filter(|name| !allowed.contains(name)),
    );

    role.sync_permissions(&permissions, user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theRoleWasSaved", role = role.name)),
        )
        .back())
}
