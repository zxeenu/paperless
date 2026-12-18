// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{PermissionName, Role, RoleAssignment, Tenant, TenantUser, User};
use app::testing::{allow, grant};
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn member_of(tenant: &Tenant, user: User) -> laravel::Result<User> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// A member holding the organization's Admin role, which grants everything.
async fn org_admin(tenant: &Tenant, admin_role: &Role) -> laravel::Result<User> {
    let user = member_of(tenant, User::factory().create().await?).await?;
    admin_role.ensure_assigned(user.id).await?;

    Ok(user)
}

async fn assignment(role: &Role, user: &User) -> laravel::Result<RoleAssignment> {
    Ok(RoleAssignment::query()
        .filter(RoleAssignment::role_id.eq(role.id) & RoleAssignment::user_id.eq(user.id))
        .first()
        .await?
        .expect("the role is assigned"))
}

fn on(app: &Application, method: &str, path: String, tenant: &Tenant, user: &User) -> TestRequest {
    let request = match method {
        "PATCH" => app.patch(path),
        "DELETE" => app.delete(path),
        _ => app.get(path),
    };

    request.header("Host", &tenant.domain).acting_as(user)
}

#[laravel::test]
async fn protected_roles_cant_be_changed_or_deleted(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let platform_admin = member_of(&tenant, User::factory().admin().create().await?).await?;
    grant(tenant.id, &platform_admin, PermissionName::ManageRoles).await?;

    assert!(admin_role.protected);

    on(
        &app,
        "PATCH",
        format!("/roles/{}", admin_role.id),
        &tenant,
        &platform_admin,
    )
    .json(json!({ "name": "Owners", "permissions": [], "active": true }))
    .await
    .assert_status(409);
    on(
        &app,
        "DELETE",
        format!("/roles/{}", admin_role.id),
        &tenant,
        &platform_admin,
    )
    .await
    .assert_status(409);

    let admin_role = Role::find_or_fail(admin_role.id).await?;
    assert_eq!(admin_role.name, Role::ADMIN);
    assert!(admin_role.deactivated_at.is_none());
    assert!(admin_role.deleted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn the_last_admin_keeps_the_role(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let ada = org_admin(&tenant, &admin_role).await?;
    // Platform admins hold the role everywhere, but aren't the organization's own admins.
    let platform_admin = member_of(&tenant, User::factory().admin().create().await?).await?;
    admin_role.ensure_assigned(platform_admin.id).await?;
    let adas = assignment(&admin_role, &ada).await?;

    on(
        &app,
        "PATCH",
        format!("/role-assignments/{}", adas.id),
        &tenant,
        &platform_admin,
    )
    .json(json!({ "active": false }))
    .await
    .assert_status(409);
    on(
        &app,
        "PATCH",
        format!("/role-assignments/{}", adas.id),
        &tenant,
        &platform_admin,
    )
    .json(json!({ "active": true, "expires_at": "2099-01-01T00:00:00Z" }))
    .await
    .assert_status(409);
    on(
        &app,
        "DELETE",
        format!("/role-assignments/{}", adas.id),
        &tenant,
        &platform_admin,
    )
    .await
    .assert_status(409);
    on(
        &app,
        "DELETE",
        format!("/users/{}/membership", ada.id),
        &tenant,
        &platform_admin,
    )
    .await
    .assert_status(409);
    app.delete(format!(
        "/platform/memberships/{}",
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(ada.id))
            .first()
            .await?
            .expect("a membership")
            .id
    ))
    .header("Host", PLATFORM)
    .acting_as(&platform_admin)
    .await
    .assert_status(409);

    let adas = assignment(&admin_role, &ada).await?;
    assert!(adas.deactivated_at.is_none() && adas.deleted_at.is_none() && adas.expires_at.is_none());
    assert!(TenantUser::is_member(tenant.id, ada.id).await?);

    // With a second admin, either may step down.
    org_admin(&tenant, &admin_role).await?;

    on(
        &app,
        "PATCH",
        format!("/role-assignments/{}", adas.id),
        &tenant,
        &platform_admin,
    )
    .json(json!({ "active": false }))
    .await
    .assert_redirect();
    on(
        &app,
        "DELETE",
        format!("/users/{}/membership", ada.id),
        &tenant,
        &platform_admin,
    )
    .await
    .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn copies_of_a_protected_role_are_ordinary_roles(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let ada = org_admin(&tenant, &admin_role).await?;

    app.post(format!("/roles/{}/copies", admin_role.id))
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_redirect();

    let copy = Role::query()
        .filter(Role::tenant_id.eq(tenant.id) & Role::name.ne(Role::ADMIN))
        .first()
        .await?
        .expect("the copy was made");
    assert!(!copy.protected);

    Ok(())
}

#[laravel::test]
async fn platform_admins_protect_and_unprotect_roles(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let manager = org_admin(&tenant, &admin_role).await?;
    let platform_admin = member_of(&tenant, User::factory().admin().create().await?).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    let rename = |name: &'static str| {
        app.patch(format!("/roles/{}", role.id))
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .json(json!({ "name": name, "permissions": [] }))
    };

    app.post(format!("/roles/{}/protection", role.id))
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    assert!(Role::find_or_fail(role.id).await?.protected);
    rename("Renamed").await.assert_status(409);

    app.get("/roles")
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_protect", true);

    app.delete(format!("/roles/{}/protection", role.id))
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    assert!(!Role::find_or_fail(role.id).await?.protected);
    rename("Renamed").await.assert_redirect();

    // The Admin role too: the organization may then change it.
    app.delete(format!("/roles/{}/protection", admin_role.id))
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    assert!(!Role::find_or_fail(admin_role.id).await?.protected);

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_protect_roles(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let manager = org_admin(&tenant, &admin_role).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;

    app.post(format!("/roles/{}/protection", role.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.delete(format!("/roles/{}/protection", admin_role.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.get("/roles")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_protect", false);

    assert!(!Role::find_or_fail(role.id).await?.protected);
    assert!(Role::find_or_fail(admin_role.id).await?.protected);

    Ok(())
}

#[laravel::test]
async fn deactivated_roles_cant_be_protected(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let platform_admin = member_of(&tenant, User::factory().admin().create().await?).await?;
    let role = Role::factory()
        .for_tenant(tenant.id)
        .state(|role, _| role.deactivated_at(Some(laravel::now().timestamp())))
        .create()
        .await?;

    app.post(format!("/roles/{}/protection", role.id))
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_status(409);

    assert!(!Role::find_or_fail(role.id).await?.protected);

    Ok(())
}

#[laravel::test]
async fn platform_admins_protect_roles_from_the_organizations_page(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let manager = org_admin(&tenant, &admin_role).await?;
    // Not a member of the organization: the platform domain doesn't need that.
    let platform_admin = User::factory().admin().create().await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("tenants.0.roles", 2)
        .equals("tenants.0.roles.0.name", "Admin")
        .equals("tenants.0.roles.0.protected", true)
        .equals("tenants.0.roles.0.holder_count", 1_u64)
        .equals("tenants.0.roles.1.protected", false);

    app.post(format!("/platform/roles/{}/protection", role.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    assert!(Role::find_or_fail(role.id).await?.protected);
    on(&app, "PATCH", format!("/roles/{}", role.id), &tenant, &manager)
        .json(json!({ "name": "Renamed", "permissions": [] }))
        .await
        .assert_status(409);

    app.delete(format!("/platform/roles/{}/protection", role.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();

    assert!(!Role::find_or_fail(role.id).await?.protected);

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_use_the_platform_protection_routes(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let manager = org_admin(&tenant, &admin_role).await?;

    app.delete(format!("/platform/roles/{}/protection", admin_role.id))
        .header("Host", PLATFORM)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    assert!(Role::find_or_fail(admin_role.id).await?.protected);

    Ok(())
}
