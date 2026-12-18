// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{Permission, PermissionAssignment, PermissionName, Role, RoleAssignment, Tenant, TenantUser, User};
use app::testing::{allow, grant};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

async fn member_of(tenant: &Tenant, user: User) -> laravel::Result<User> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

#[laravel::test]
async fn the_profile_shows_the_users_details_and_where_each_ability_comes_from(
    app: Application,
) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().create().await?).await?;
    member_of(&elsewhere, user.clone()).await?;
    allow(tenant.id, &PermissionName::ALL).await?;

    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows, PermissionName::ViewUsers], user.id)
        .await?;
    RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &user)
        .state(|assignment, _| assignment.expires_at(Some(laravel::now().plus(7.days()))))
        .create()
        .await?;
    grant(tenant.id, &user, PermissionName::ViewUsers).await?;

    // Grants that don't count right now aren't shown.
    grant(tenant.id, &user, PermissionName::DownloadAnyDocument).await?;
    let download_any = Permission::query()
        .filter(Permission::name.eq(PermissionName::DownloadAnyDocument))
        .pluck(Permission::id)
        .await?;
    PermissionAssignment::query()
        .filter(PermissionAssignment::user_id.eq(user.id) & PermissionAssignment::permission_id.is_in(&download_any))
        .update()
        .expires_at(Some(laravel::now().minus(1.minute())))
        .await?;
    grant(elsewhere.id, &user, PermissionName::ManageRoles).await?;

    let page = app
        .get("/profile")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .equals("user.email", user.email.clone())
        .equals("user.platform_admin", false)
        .equals("organization.name", tenant.name.clone())
        .has_count("organizations", 2)
        .has_count("abilities", 2)
        .equals("abilities.0.permission", "workflows.start")
        .equals("abilities.0.sources.0.kind", "role")
        .equals("abilities.0.sources.0.name", role.name.clone())
        .equals("abilities.1.permission", "users.view")
        .has_count("abilities.1.sources", 2)
        .has_count("missing", PermissionName::ALL.len() - 2);

    Ok(())
}

#[laravel::test]
async fn the_profile_marks_platform_admins_abilities(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, User::factory().admin().create().await?).await?;

    app.get("/profile")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("user.platform_admin", true)
        .has_count("abilities", PermissionName::ALL.len())
        .equals("abilities.0.sources", json!([{ "kind": "platform_admin" }]))
        .has_count("missing", 0);

    Ok(())
}

#[laravel::test]
async fn the_profile_needs_a_signed_in_member(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/profile")
        .header("Host", &tenant.domain)
        .await
        .assert_redirect();

    Ok(())
}
