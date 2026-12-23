// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Permission, PermissionAssignment, PermissionName, Role, RoleAssignment, RolePermission, Tenant, TenantPermission,
    User, UserRole,
};
use app::testing::{allow, join};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

async fn permission(name: PermissionName) -> laravel::Result<Permission> {
    Permission::query()
        .filter(Permission::name.eq(name))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(500))
}

/// A role in `tenant` that grants `name`, assigned to `user`.
async fn role_granting(
    tenant: &Tenant,
    user: &User,
    name: PermissionName,
) -> laravel::Result<(Role, RolePermission, RoleAssignment)> {
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    let grant = RolePermission::factory()
        .for_(RolePermission::role, &role)
        .for_(RolePermission::permission, &permission(name).await?)
        .create()
        .await?;
    let assignment = RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, user)
        .create()
        .await?;

    Ok((role, grant, assignment))
}

#[laravel::test]
async fn every_permission_is_seeded(_app: Application) -> laravel::Result<()> {
    for name in PermissionName::ALL {
        permission(name).await?;
    }

    Ok(())
}

#[laravel::test]
async fn a_role_grants_its_permissions_in_its_tenant_only(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let elsewhere = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    let (_, grant, _) = role_granting(&tenant, &user, PermissionName::StartWorkflows).await?;

    assert_eq!(grant.tenant_id, tenant.id);
    assert!(user.has_permission(tenant.id, PermissionName::StartWorkflows).await?);
    assert!(!user.has_permission(tenant.id, PermissionName::ViewUsers).await?);
    assert!(
        !user
            .has_permission(elsewhere.id, PermissionName::StartWorkflows)
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn a_direct_grant_gives_the_permission(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let user = User::factory().create().await?;
    let colleague = User::factory().create().await?;

    PermissionAssignment::factory()
        .for_tenant(tenant.id)
        .for_(PermissionAssignment::user, &user)
        .for_(
            PermissionAssignment::permission,
            &permission(PermissionName::ViewUsers).await?,
        )
        .create()
        .await?;

    assert!(user.has_permission(tenant.id, PermissionName::ViewUsers).await?);
    assert!(!colleague.has_permission(tenant.id, PermissionName::ViewUsers).await?);

    Ok(())
}

#[laravel::test]
async fn grants_count_until_they_expire(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let user = User::factory().create().await?;
    let mut grant = PermissionAssignment::factory()
        .for_tenant(tenant.id)
        .for_(PermissionAssignment::user, &user)
        .for_(
            PermissionAssignment::permission,
            &permission(PermissionName::ViewUsers).await?,
        )
        .state(|grant, _| grant.expires_at(Some(laravel::now().plus(1.day()))))
        .create()
        .await?;

    assert!(user.has_permission(tenant.id, PermissionName::ViewUsers).await?);

    grant
        .update()
        .expires_at(Some(laravel::now().minus(1.minute())))
        .await?;

    assert!(!user.has_permission(tenant.id, PermissionName::ViewUsers).await?);

    Ok(())
}

#[laravel::test]
async fn deactivating_or_deleting_any_link_removes_a_role_permission(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let admin = User::factory().create().await?;
    let name = PermissionName::StartWorkflows;

    let user = User::factory().create().await?;
    let (mut role, _, _) = role_granting(&tenant, &user, name).await?;
    role.update()
        .deactivated_at(Some(laravel::now()))
        .deactivated_by_user_id(Some(admin.id))
        .await?;
    assert!(!user.has_permission(tenant.id, name).await?, "deactivated role");

    let user = User::factory().create().await?;
    let (_, mut grant, _) = role_granting(&tenant, &user, name).await?;
    grant
        .update()
        .deleted_at(Some(laravel::now()))
        .deleted_by_user_id(Some(admin.id))
        .await?;
    assert!(!user.has_permission(tenant.id, name).await?, "deleted role grant");

    let user = User::factory().create().await?;
    let (_, _, mut assignment) = role_granting(&tenant, &user, name).await?;
    assignment
        .update()
        .expires_at(Some(laravel::now().minus(1.minute())))
        .await?;
    assert!(!user.has_permission(tenant.id, name).await?, "expired assignment");

    Ok(())
}

#[laravel::test]
async fn the_admin_role_grants_every_permission_and_is_created_once(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let user = User::factory().create().await?;

    let role = Role::ensure_admin(tenant.id).await?;
    let again = Role::ensure_admin(tenant.id).await?;
    assert_eq!(role.id, again.id);

    let grants = RolePermission::query()
        .filter(RolePermission::role_id.eq(role.id))
        .count()
        .await?;
    assert_eq!(grants, PermissionName::ALL.len() as u64);

    RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &user)
        .create()
        .await?;

    for name in PermissionName::ALL {
        assert!(user.has_permission(tenant.id, name).await?);
    }

    Ok(())
}

#[laravel::test]
async fn platform_admins_get_every_tenants_admin_role(_app: Application) -> laravel::Result<()> {
    let tenants = [Tenant::factory().create().await?, Tenant::factory().create().await?];
    let platform_admin = User::factory().admin().create().await?;
    let customer = User::factory().create().await?;

    app::seeders::permissions().await?;
    app::seeders::permissions().await?;

    for tenant in &tenants {
        for name in PermissionName::ALL {
            assert!(platform_admin.has_permission(tenant.id, name).await?);
            assert!(!customer.has_permission(tenant.id, name).await?);
        }

        let assignments = RoleAssignment::query()
            .filter(RoleAssignment::tenant_id.eq(tenant.id) & RoleAssignment::user_id.eq(platform_admin.id))
            .count()
            .await?;
        assert_eq!(assignments, 1);
    }

    Ok(())
}

async fn member_named(tenant: &Tenant, name: &str) -> laravel::Result<User> {
    let user = User::factory().named(name).create().await?;
    join(tenant, &user).await?;

    Ok(user)
}

#[laravel::test]
async fn the_holders_of_a_permission_are_whoever_has_it(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    allow(tenant.id, &PermissionName::ALL).await?;
    let elsewhere = Tenant::factory().create().await?;
    let name = PermissionName::DecideRecalls;

    let direct = member_named(&tenant, "Direct").await?;
    PermissionAssignment::factory()
        .for_tenant(tenant.id)
        .for_(PermissionAssignment::user, &direct)
        .for_(PermissionAssignment::permission, &permission(name).await?)
        .create()
        .await?;
    let expired = member_named(&tenant, "Expired").await?;
    PermissionAssignment::factory()
        .for_tenant(tenant.id)
        .for_(PermissionAssignment::user, &expired)
        .for_(PermissionAssignment::permission, &permission(name).await?)
        .state(|grant, _| grant.expires_at(Some(laravel::now().minus(1.minute()))))
        .create()
        .await?;
    let through_role = member_named(&tenant, "Through role").await?;
    role_granting(&tenant, &through_role, name).await?;
    let lapsed_role = member_named(&tenant, "Lapsed role").await?;
    let (mut role, _, _) = role_granting(&tenant, &lapsed_role, name).await?;
    role.update().deactivated_at(Some(laravel::now())).await?;
    let other_permission = member_named(&tenant, "Other permission").await?;
    role_granting(&tenant, &other_permission, PermissionName::ViewUsers).await?;
    let platform_admin = User::factory()
        .named("Platform admin")
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    join(&tenant, &platform_admin).await?;
    // Holds it elsewhere but isn't a member here.
    let outsider = User::factory().create().await?;
    role_granting(&elsewhere, &outsider, name).await?;

    let mut expected = Vec::new();
    for user in [
        &direct,
        &expired,
        &through_role,
        &lapsed_role,
        &other_permission,
        &platform_admin,
    ] {
        if user.has_permission(tenant.id, name).await? {
            expected.push(user.name.clone());
        }
    }
    let holders = |tenant_id| async move {
        let users = User::holding(tenant_id, name).await?;
        Ok::<_, laravel::Error>(users.into_iter().map(|user| user.name).collect::<Vec<_>>())
    };

    assert_eq!(expected, ["Direct", "Through role", "Platform admin"]);
    assert_eq!(holders(tenant.id).await?, ["Direct", "Platform admin", "Through role"]);

    // An organization that isn't allowed the permission leaves only platform admins holding it.
    TenantPermission::sync(tenant.id, &[PermissionName::ViewUsers], None).await?;
    assert!(!direct.has_permission(tenant.id, name).await?);
    assert_eq!(holders(tenant.id).await?, ["Platform admin"]);

    Ok(())
}
