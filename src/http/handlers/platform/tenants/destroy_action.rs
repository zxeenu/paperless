use laravel::auth::Authenticated;
use laravel::db;
use laravel::feature::{self, AnyFlag, HasFeatures as _};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::delete;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{
    Document, FeatureChange, Folder, FolderDocument, FolderShare, Group, GroupMember, GroupShareGrant,
    PermissionAssignment, Role, RoleAssignment, RolePermission, Tenant, TenantPermission, TenantUser, User,
    UserSignatureDocument,
};

/// Deletes an organization that nobody belongs to and that holds no documents or signatures,
/// with its roles, grants, allowed permissions, groups and folders. Its audit entries, user logs
/// and impersonation logs are kept as they are.
#[delete(
    path = "/platform/tenants/{tenant}",
    group = Platform,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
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
        laravel::abort!(
            StatusCode::CONFLICT,
            "Remove its members before deleting the organization."
        );
    }
    if Document::scoped(tenant.id).exists().await? || UserSignatureDocument::scoped(tenant.id).exists().await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            "The organization has documents or signatures, so it can't be deleted."
        );
    }

    let id = tenant.id;
    db::transaction(async |_| {
        PermissionAssignment::scoped(id).delete().await?;
        RoleAssignment::scoped(id).delete().await?;
        RolePermission::scoped(id).delete().await?;
        Role::scoped(id).delete().await?;
        TenantPermission::scoped(id).delete().await?;
        FolderShare::scoped(id).delete().await?;
        FolderDocument::scoped(id).delete().await?;
        Folder::scoped(id).delete().await?;
        GroupMember::scoped(id).delete().await?;
        GroupShareGrant::scoped(id).delete().await?;
        Group::scoped(id).delete().await?;
        FeatureChange::query()
            .filter(FeatureChange::tenant_id.eq(id))
            .delete()
            .await?;
        Tenant::query().filter(Tenant::id.eq(id)).delete().await?;

        Ok(())
    })
    .await?;

    for flag in feature::defined().filter(AnyFlag::is_for::<Tenant>) {
        tenant.features().forget(flag).await?;
    }

    Ok(inertia
        .flash("message", Message::info(format!("{} was deleted.", tenant.name)))
        .back())
}
