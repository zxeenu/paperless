use laravel::auth::Authenticated;
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{
    Document, ImpersonationLog, PermissionAssignment, Role, RoleAssignment, RolePermission, Tenant, TenantPermission,
    TenantUser, User, UserSignatureDocument,
};

/// Deletes an organization that nobody belongs to and that holds no documents or signatures,
/// with its roles, grants and allowed permissions. Impersonation logs are kept, without it.
#[delete(
    path = "/platform/tenants/{tenant}",
    group = Platform,
    responses(302, 404, 409),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    inertia: Inertia,
    Bound(tenant): Bound<Tenant>,
) -> laravel::Result<HttpResponse> {
    if TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id))
        .exists()
        .await?
    {
        laravel::abort!(409, "Remove its members before deleting the organization.");
    }
    if Document::query()
        .filter(Document::tenant_id.eq(tenant.id))
        .exists()
        .await?
        || UserSignatureDocument::query()
            .filter(UserSignatureDocument::tenant_id.eq(tenant.id))
            .exists()
            .await?
    {
        laravel::abort!(
            409,
            "The organization has documents or signatures, so it can't be deleted."
        );
    }

    let id = tenant.id;
    db::transaction(async |_| {
        ImpersonationLog::query()
            .filter(ImpersonationLog::tenant_id.eq(id))
            .update()
            .tenant_id(None::<uuid::Uuid>)
            .await?;
        PermissionAssignment::query()
            .filter(PermissionAssignment::tenant_id.eq(id))
            .delete()
            .await?;
        RoleAssignment::query()
            .filter(RoleAssignment::tenant_id.eq(id))
            .delete()
            .await?;
        RolePermission::query()
            .filter(RolePermission::tenant_id.eq(id))
            .delete()
            .await?;
        Role::query().filter(Role::tenant_id.eq(id)).delete().await?;
        TenantPermission::query()
            .filter(TenantPermission::tenant_id.eq(id))
            .delete()
            .await?;
        Tenant::query().filter(Tenant::id.eq(id)).delete().await?;

        Ok(())
    })
    .await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was deleted.", tenant.name)))
        .back())
}
