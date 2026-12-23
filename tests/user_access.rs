// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{PermissionAssignment, PermissionName, Role, RoleAssignment, Tenant, User};
use app::testing::{OnTenant, allow, member_of, member_with};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

async fn access_manager(tenant: &Tenant) -> laravel::Result<User> {
    allow(tenant.id, &PermissionName::ALL).await?;
    let user = member_with(tenant, &[PermissionName::ManageAccess]).await?;

    Ok(user)
}

fn in_days(days: i64) -> String {
    laravel::now().plus(days.days()).timestamp().to_string()
}

#[laravel::test]
async fn managers_assign_roles_until_an_expiry(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = access_manager(&tenant).await?;
    let member = member_of(&tenant).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows], manager.id)
        .await?;

    let assign = |body: serde_json::Value| {
        app.post(format!("/users/{}/role-assignments", member.id))
            .on(&tenant)
            .acting_as(&manager)
            .json(body)
    };

    assign(json!({ "role_id": role.id, "expires_at": in_days(-1) }))
        .await
        .assert_unprocessable();

    assign(json!({ "role_id": role.id, "expires_at": in_days(7) }))
        .await
        .assert_redirect();
    assert!(member.has_permission(tenant.id, PermissionName::StartWorkflows).await?);

    assign(json!({ "role_id": role.id })).await.assert_unprocessable();

    // Another organization's role can't be assigned.
    let foreign = Role::factory().create().await?;
    assign(json!({ "role_id": foreign.id })).await.assert_unprocessable();

    app.get(format!("/users/{}/access", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Access")
        .has_count("access.roles", 1)
        .equals("access.roles.0.role_name", role.name.as_str())
        .equals("access.roles.0.status", "active")
        .equals("access.held", json!(["workflows.start"]))
        .equals("can_delete", false);

    Ok(())
}

#[laravel::test]
async fn direct_grants_can_be_deactivated_reactivated_and_expire(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = access_manager(&tenant).await?;
    let member = member_of(&tenant).await?;
    let can_view_users = || member.has_permission(tenant.id, PermissionName::ViewUsers);

    app.post(format!("/users/{}/permission-assignments", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({ "permission": "users.view" }))
        .await
        .assert_redirect();
    assert!(can_view_users().await?);

    let grant = PermissionAssignment::query()
        .filter(PermissionAssignment::user_id.eq(member.id))
        .first()
        .await?
        .expect("the permission was granted");
    let update = |body: serde_json::Value| {
        app.patch(format!("/permission-assignments/{}", grant.id))
            .on(&tenant)
            .acting_as(&manager)
            .json(body)
    };

    update(json!({ "expires_at": null, "active": false }))
        .await
        .assert_redirect();
    assert!(!can_view_users().await?);
    let deactivated = PermissionAssignment::find_or_fail(grant.id).await?;
    assert_eq!(deactivated.deactivated_by_user_id, Some(manager.id));

    update(json!({ "expires_at": in_days(1), "active": true }))
        .await
        .assert_redirect();
    assert!(can_view_users().await?);

    update(json!({ "expires_at": in_days(-1), "active": true }))
        .await
        .assert_unprocessable();

    // Once the expiry passes, the grant stops counting and shows as expired.
    grant
        .clone()
        .update()
        .expires_at(Some(laravel::now().minus(1.minute()).timestamp()))
        .await?;
    assert!(!can_view_users().await?);
    app.get(format!("/users/{}/access", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("access.permissions.0.status", "expired")
        .equals("access.held", json!([]));

    Ok(())
}

#[laravel::test]
async fn access_needs_the_manage_access_permission(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;

    app.get(format!("/users/{}/access", colleague.id))
        .on(&tenant)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post(format!("/users/{}/permission-assignments", member.id))
        .on(&tenant)
        .acting_as(&member)
        .json(json!({ "permission": "roles.manage" }))
        .await
        .assert_forbidden();

    // Only the organization's members have access pages.
    let manager = access_manager(&tenant).await?;
    let outsider = User::factory().create().await?;
    app.get(format!("/users/{}/access", outsider.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_delete_access(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = access_manager(&tenant).await?;
    let platform_admin = User::factory().admin().member_of(tenant.id).create().await?;
    let member = member_of(&tenant).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    let assignment = RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &member)
        .create()
        .await?;
    let path = format!("/role-assignments/{}", assignment.id);

    app.delete(path.clone())
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.delete(path)
        .on(&tenant)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    let assignment = RoleAssignment::find_or_fail(assignment.id).await?;
    assert_eq!(assignment.deleted_by_user_id, Some(platform_admin.id));

    Ok(())
}
