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
