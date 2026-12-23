// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{PermissionName, Role, RoleAssignment, RolePermission, Tenant, User};
use app::testing::{OnTenant, allow, grant, member_of, member_with};
use laravel::testing::prelude::*;
use serde_json::json;

async fn role_manager(tenant: &Tenant) -> laravel::Result<User> {
    allow(tenant.id, &PermissionName::ALL).await?;
    let user = member_with(tenant, &[PermissionName::ManageRoles]).await?;

    Ok(user)
}

#[laravel::test]
async fn managers_create_roles_that_grant_their_permissions(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = role_manager(&tenant).await?;
    let holder = member_of(&tenant).await?;
    Role::ensure_admin(tenant.id).await?;

    app.post("/roles")
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({
            "name": "Department head",
            "description": "Runs a department.",
            "permissions": ["workflows.start", "documents.download_any"],
        }))
        .await
        .assert_redirect();

    let role = Role::query()
        .filter(Role::tenant_id.eq(tenant.id) & Role::name.eq("Department head"))
        .first()
        .await?
        .expect("the role was created");
    RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &holder)
        .create()
        .await?;

    assert_eq!(
        holder.held_permissions(tenant.id).await?,
        [PermissionName::StartWorkflows, PermissionName::DownloadAnyDocument]
    );

    app.get("/roles")
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Roles/Index")
        .has_count("roles", 2)
        .equals("roles.0.name", "Admin")
        .equals("roles.0.protected", true)
        .equals("roles.1.name", "Department head")
        .equals(
            "roles.1.permissions",
            json!(["workflows.start", "documents.download_any"]),
        )
        .equals("roles.1.member_count", 1_u64)
        .equals("can_delete", false);

    // Names are unique among the tenant's roles.
    app.post("/roles")
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({ "name": "Department head", "permissions": [] }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn roles_need_the_manage_roles_permission(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;

    app.get("/roles")
        .on(&tenant)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post("/roles")
        .on(&tenant)
        .acting_as(&member)
        .json(json!({ "name": "Clerk", "permissions": [] }))
        .await
        .assert_forbidden();
    app.patch(format!("/roles/{}", role.id))
        .on(&tenant)
        .acting_as(&member)
        .json(json!({ "name": "Clerk", "permissions": [] }))
        .await
        .assert_forbidden();

    // Another organization's roles stay hidden.
    let elsewhere = Tenant::factory().create().await?;
    let manager = role_manager(&elsewhere).await?;
    app.patch(format!("/roles/{}", role.id))
        .on(&elsewhere)
        .acting_as(&manager)
        .json(json!({ "name": "Clerk", "permissions": [] }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn updating_a_role_changes_what_its_holders_can_do(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = role_manager(&tenant).await?;
    let holder = member_of(&tenant).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows, PermissionName::ViewUsers], manager.id)
        .await?;
    RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &holder)
        .create()
        .await?;

    let update = |body: serde_json::Value| {
        app.patch(format!("/roles/{}", role.id))
            .on(&tenant)
            .acting_as(&manager)
            .json(body)
    };

    update(json!({ "name": "Reviewer", "permissions": ["users.view", "documents.download_any"] }))
        .await
        .assert_redirect();
    assert_eq!(
        holder.held_permissions(tenant.id).await?,
        [PermissionName::ViewUsers, PermissionName::DownloadAnyDocument]
    );
    assert_eq!(Role::find_or_fail(role.id).await?.name, "Reviewer");

    // A dropped permission is deactivated, not deleted, and comes back when it is chosen again.
    let dropped = RolePermission::query()
        .filter(RolePermission::role_id.eq(role.id) & RolePermission::deactivated_at.is_not_null())
        .first()
        .await?
        .expect("the dropped grant is kept");
    assert_eq!(dropped.deactivated_by_user_id, Some(manager.id));

    update(json!({ "name": "Reviewer", "permissions": ["workflows.start"], "active": false }))
        .await
        .assert_redirect();
    assert!(holder.held_permissions(tenant.id).await?.is_empty());

    update(json!({ "name": "Reviewer", "permissions": ["workflows.start"], "active": true }))
        .await
        .assert_redirect();
    assert_eq!(
        holder.held_permissions(tenant.id).await?,
        [PermissionName::StartWorkflows]
    );
    assert_eq!(
        RolePermission::query()
            .filter(RolePermission::role_id.eq(role.id))
            .count()
            .await?,
        3
    );

    Ok(())
}

#[laravel::test]
async fn the_admin_role_cant_be_changed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = role_manager(&tenant).await?;
    let admin = Role::ensure_admin(tenant.id).await?;

    app.patch(format!("/roles/{}", admin.id))
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({ "name": "Admin", "permissions": [], "active": false }))
        .await
        .assert_conflict();

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_delete_roles(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = role_manager(&tenant).await?;
    let platform_admin = User::factory().admin().member_of(tenant.id).create().await?;
    grant(tenant.id, &platform_admin, PermissionName::ManageRoles).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;

    app.delete(format!("/roles/{}", role.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.get("/roles")
        .on(&tenant)
        .acting_as(&platform_admin)
        .await
        .assert_inertia()
        .equals("can_delete", true);
    app.delete(format!("/roles/{}", role.id))
        .on(&tenant)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    let role = Role::find_or_fail(role.id).await?;
    assert!(role.deleted_at.is_some());
    assert_eq!(role.deleted_by_user_id, Some(platform_admin.id));

    Ok(())
}
