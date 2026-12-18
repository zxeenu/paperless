// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{PermissionName, Role, RoleAssignment, Tenant, TenantPermission, TenantUser, User};
use app::testing::{allow, grant};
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

#[laravel::test]
async fn permissions_the_organization_isnt_allowed_stop_working(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    grant(tenant.id, &user, PermissionName::ViewUsers).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows], user.id)
        .await?;
    RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &user)
        .create()
        .await?;

    assert_eq!(user.held_permissions(tenant.id).await?, [PermissionName::ViewUsers]);

    allow(tenant.id, &[PermissionName::StartWorkflows]).await?;
    assert_eq!(
        user.held_permissions(tenant.id).await?,
        [PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );

    TenantPermission::sync(tenant.id, &[PermissionName::StartWorkflows], None).await?;
    assert_eq!(
        user.held_permissions(tenant.id).await?,
        [PermissionName::StartWorkflows]
    );

    Ok(())
}

#[laravel::test]
async fn roles_and_grants_only_offer_and_accept_allowed_permissions(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant, User::factory().create().await?).await?;
    let member = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &manager, PermissionName::ManageRoles).await?;
    grant(tenant.id, &manager, PermissionName::ManageAccess).await?;

    app.get("/roles")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "permissions",
            json!([
                { "name": "roles.manage", "label": PermissionName::ManageRoles.label(), "description": PermissionName::ManageRoles.description(), "requires_two_factor": true },
                { "name": "users.manage_access", "label": PermissionName::ManageAccess.label(), "description": PermissionName::ManageAccess.description(), "requires_two_factor": true },
            ]),
        );

    app.post("/roles")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "name": "Clerk", "permissions": ["workflows.start"] }))
        .await
        .assert_unprocessable();
    app.post(format!("/users/{}/permission-assignments", member.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "permission": "workflows.start" }))
        .await
        .assert_unprocessable();

    app.get(format!("/users/{}/access", member.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("access.permission_options", 2);

    Ok(())
}

#[laravel::test]
async fn roles_can_be_duplicated(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &manager, PermissionName::ManageRoles).await?;
    allow(tenant.id, &[PermissionName::StartWorkflows, PermissionName::ViewUsers]).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows, PermissionName::ViewUsers], manager.id)
        .await?;
    RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &manager)
        .create()
        .await?;

    // A permission the organization lost isn't copied.
    TenantPermission::sync(
        tenant.id,
        &[PermissionName::StartWorkflows, PermissionName::ManageRoles],
        None,
    )
    .await?;

    for _ in 0..2 {
        app.post(format!("/roles/{}/copies", role.id))
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .await
            .assert_redirect();
    }

    let first = Role::query()
        .filter(Role::tenant_id.eq(tenant.id) & Role::name.eq(format!("Copy of {}", role.name)))
        .first()
        .await?
        .expect("the copy was created");
    assert_eq!(first.description, role.description);
    assert_eq!(first.granted_permissions().await?, [PermissionName::StartWorkflows]);

    let second = Role::query()
        .filter(Role::tenant_id.eq(tenant.id) & Role::name.eq(format!("Copy of {} (2)", role.name)))
        .exists()
        .await?;
    assert!(second);

    let copy_holders = RoleAssignment::query()
        .filter(RoleAssignment::role_id.eq(first.id))
        .count()
        .await?;
    assert_eq!(copy_holders, 0);

    // Another organization's roles stay hidden.
    let elsewhere = Tenant::factory().create().await?;
    let outsider = member_of(&elsewhere, User::factory().create().await?).await?;
    grant(elsewhere.id, &outsider, PermissionName::ManageRoles).await?;
    app.post(format!("/roles/{}/copies", role.id))
        .header("Host", &elsewhere.domain)
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn platform_admins_set_and_copy_an_organizations_permissions(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    member_of(&acme, User::factory().create().await?).await?;
    allow(globex.id, &PermissionName::ALL).await?;

    app.patch(format!("/platform/tenants/{}/permissions", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "permissions": ["workflows.start", "users.view"] }))
        .await
        .assert_redirect();
    assert_eq!(
        TenantPermission::allowed(acme.id).await?,
        [PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );

    app.patch(format!("/platform/tenants/{}/permissions", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "permissions": ["users.view"] }))
        .await
        .assert_redirect();
    let removed = TenantPermission::query()
        .filter(TenantPermission::tenant_id.eq(acme.id) & TenantPermission::deleted_at.is_not_null())
        .first()
        .await?
        .expect("the removed allowance is kept, deleted");
    assert_eq!(removed.deleted_by_user_id, Some(admin.id));

    let mut tenants = [acme.clone(), globex.clone()];
    tenants.sort_by(|a, b| a.name.cmp(&b.name));
    let acme_index = tenants.iter().position(|tenant| tenant.id == acme.id).unwrap();

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Tenants/Index")
        .has_count("permission_options", PermissionName::ALL.len())
        .equals(&format!("tenants.{acme_index}.member_count"), 1_u64)
        .equals(&format!("tenants.{acme_index}.permissions"), json!(["users.view"]));

    let copy = |from: serde_json::Value| {
        app.post(format!("/platform/tenants/{}/permission-copies", acme.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "from_tenant_id": from }))
    };
    copy(json!(acme.id)).await.assert_unprocessable();
    copy(json!(globex.id)).await.assert_redirect();
    assert_eq!(TenantPermission::allowed(acme.id).await?, PermissionName::ALL);

    // Organization members, even admins of one, can't change what it's allowed.
    let customer = User::factory().create().await?;
    app.patch(format!("/platform/tenants/{}/permissions", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .json(json!({ "permissions": [] }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_seeder_allows_every_permission_only_to_organizations_never_configured(
    _app: Application,
) -> laravel::Result<()> {
    let fresh = Tenant::factory().create().await?;
    let configured = Tenant::factory().create().await?;
    TenantPermission::sync(configured.id, &[PermissionName::ViewUsers], None).await?;
    TenantPermission::sync(configured.id, &[], None).await?;

    app::seeders::permissions().await?;

    assert_eq!(TenantPermission::allowed(fresh.id).await?, PermissionName::ALL);
    assert!(TenantPermission::allowed(configured.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn policies_deny_permissions_the_organization_has_lost(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &user, PermissionName::ViewUsers).await?;
    grant(tenant.id, &user, PermissionName::ManageAccess).await?;

    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_view_users", true);

    TenantPermission::sync(tenant.id, &[PermissionName::ManageAccess], None).await?;

    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_forbidden();

    // The grant is still there, marked as granting nothing.
    app.get(format!("/users/{}/access", user.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_view_users", false)
        .equals("access.held", json!(["users.manage_access"]))
        .equals("access.permissions.0.permission", "users.view")
        .equals("access.permissions.0.status", "not_allowed")
        .equals("access.permissions.1.status", "active");

    Ok(())
}

#[laravel::test]
async fn saving_a_role_keeps_grants_the_organization_has_lost(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &manager, PermissionName::ManageRoles).await?;
    allow(tenant.id, &[PermissionName::StartWorkflows, PermissionName::ViewUsers]).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows, PermissionName::ViewUsers], manager.id)
        .await?;

    TenantPermission::sync(
        tenant.id,
        &[PermissionName::StartWorkflows, PermissionName::ManageRoles],
        None,
    )
    .await?;

    // The form only shows what's allowed, so it sends the role without users.view.
    app.patch(format!("/roles/{}", role.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "name": role.name, "permissions": ["workflows.start"] }))
        .await
        .assert_redirect();

    assert_eq!(
        role.granted_permissions().await?,
        [PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );

    Ok(())
}

#[laravel::test]
async fn platform_admins_hold_every_permission_whatever_the_organization_is_allowed(
    app: Application,
) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let platform_admin = member_of(&tenant, User::factory().admin().create().await?).await?;
    let tenant_admin = member_of(&tenant, User::factory().create().await?).await?;
    Role::ensure_admin(tenant.id)
        .await?
        .ensure_assigned(tenant_admin.id)
        .await?;
    TenantPermission::sync(tenant.id, &[PermissionName::ViewUsers], None).await?;

    assert_eq!(platform_admin.held_permissions(tenant.id).await?, PermissionName::ALL);
    assert_eq!(
        tenant_admin.held_permissions(tenant.id).await?,
        [PermissionName::ViewUsers]
    );

    app.get(format!("/users/{}/access", tenant_admin.id))
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_ok();
    app.get(format!("/users/{}/access", platform_admin.id))
        .header("Host", &tenant.domain)
        .acting_as(&tenant_admin)
        .await
        .assert_forbidden();

    Ok(())
}
