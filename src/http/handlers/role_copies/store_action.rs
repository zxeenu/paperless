use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::routing::Bound;
use route_macros::post;

use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, RolePolicy, TenantPermission, User};

/// Duplicates a role as "Copy of …", with its description and the permissions it grants that the
/// organization is still allowed. Nobody is assigned the copy.
#[post(
    path = "/roles/{role}/copies",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Role>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(role): Bound<Role>,
) -> laravel::Result<HttpResponse> {
    user.authorize(RolePolicy::manage, ()).await?;

    if role.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    let allowed = TenantPermission::allowed(role.tenant_id).await?;
    let permissions: Vec<_> = role
        .granted_permissions()
        .await?
        .into_iter()
        .filter(|name| allowed.contains(name))
        .collect();

    let copy = create!(Role {
        tenant_id: role.tenant_id,
        name: free_copy_name(role.tenant_id, &role.name).await?,
        description: role.description.clone(),
    })
    .await?;

    copy.sync_permissions(&permissions, user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.wasCreated2", copy = copy.name)),
        )
        .back())
}

/// "Copy of {name}", numbered when that is taken.
async fn free_copy_name(tenant_id: uuid::Uuid, name: &str) -> laravel::Result<String> {
    let base = format!("Copy of {name}");
    let taken = Role::scoped(tenant_id)
        .filter(Role::deleted_at.is_null() & Role::name.starts_with(&base))
        .pluck(Role::name)
        .await?;

    Ok(std::iter::once(base.clone())
        .chain((2..).map(|n| format!("{base} ({n})")))
        .find(|candidate| !taken.contains(candidate))
        .expect("an unused name"))
}
