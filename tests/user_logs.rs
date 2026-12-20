// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{PermissionName, Role, RoleAssignment, Tenant, TenantUser, User, UserLog};
use app::testing::grant;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn member_of(tenant: &Tenant, name: &'static str) -> laravel::Result<User> {
    let user = User::factory().state(move |user, _| user.name(name)).create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn manager_of(tenant: &Tenant) -> laravel::Result<User> {
    let manager = member_of(tenant, "Max Manager").await?;
    for permission in [
        PermissionName::ViewUsers,
        PermissionName::ManageUsers,
        PermissionName::ManageAccess,
    ] {
        grant(tenant.id, &manager, permission).await?;
    }

    Ok(manager)
}

async fn actions(user: &User) -> laravel::Result<Vec<String>> {
    UserLog::query()
        .filter(UserLog::user_id.eq(user.id))
        .order_by(UserLog::created_at.asc())
        .pluck(UserLog::action)
        .await
}

#[laravel::test]
async fn changes_made_in_an_organization_are_logged_with_who_made_them(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = manager_of(&tenant).await?;
    let member = member_of(&tenant, "Ada").await?;
    let role = Role::factory()
        .for_tenant(tenant.id)
        .state(|role, _| role.name("Reviewer"))
        .create()
        .await?;
    let as_manager =
        |request: laravel::testing::TestRequest| request.header("Host", &tenant.domain).acting_as(&manager);

    as_manager(app.post(format!("/users/{}/role-assignments", member.id)))
        .json(json!({ "role_id": role.id }))
        .await
        .assert_redirect();
    let assignment = RoleAssignment::query()
        .filter(RoleAssignment::user_id.eq(member.id))
        .first()
        .await?
        .expect("assigned");
    as_manager(app.patch(format!("/role-assignments/{}", assignment.id)))
        .json(json!({ "expires_at": null, "active": false }))
        .await
        .assert_redirect();

    assert_eq!(actions(&member).await?, ["role.assigned", "role.updated"]);

    as_manager(app.get(format!("/users/{}/log", member.id)))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Log")
        .has_count("entries", 2)
        .equals("entries.0.summary", "Reviewer role changed")
        .equals("entries.0.details", json!(["Active: yes → no"]))
        .equals("entries.0.actor_name", "Max Manager")
        .equals("entries.0.organization", tenant.name.clone())
        .equals("entries.1.summary", "Given the Reviewer role");

    Ok(())
}

#[laravel::test]
async fn an_organization_sees_its_own_entries_and_the_account_itself(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    let member = member_of(&acme, "Ada").await?;
    TenantUser::factory()
        .for_tenant(globex.id)
        .for_user(member.id)
        .create()
        .await?;
    let outsider = User::factory().create().await?;
    let platform_admin = User::factory().admin().create().await?;

    UserLog::record(member.id, Some(globex.id), None, "membership.added", None).await?;
    UserLog::record(member.id, None, Some(member.id), "password.changed", None).await?;
    UserLog::record(member.id, Some(acme.id), Some(manager.id), "password.reset_sent", None).await?;

    let log = |viewer: &User, user: &User| {
        app.get(format!("/users/{}/log", user.id))
            .header("Host", &acme.domain)
            .acting_as(viewer)
    };
    log(&manager, &member)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("entries", 2);
    log(&manager, &outsider).await.assert_not_found();
    log(&member, &member).await.assert_forbidden();

    app.get(format!("/platform/users/{}/log", member.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Users/Log")
        .has_count("entries", 3);

    Ok(())
}

#[laravel::test]
async fn platform_changes_and_leaving_and_rejoining_are_logged(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = manager_of(&tenant).await?;
    let member = member_of(&tenant, "Ada").await?;
    let platform_admin = User::factory().admin().create().await?;

    // Saving again without a change records nothing.
    for _ in 0..2 {
        app.patch(format!("/platform/users/{}", member.id))
            .header("Host", PLATFORM)
            .acting_as(&platform_admin)
            .json(json!({ "name": "Ada Lovelace", "email": member.email, "platform_admin": false, "disabled": true }))
            .await
            .assert_redirect();
    }
    app.delete(format!("/platform/users/{}/two-factor", member.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();
    app.delete(format!("/users/{}/membership", member.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect();
    let mail = laravel::mail::fake();
    app.post(format!("/users/{}/membership", member.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect();
    app::testing::accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_redirect();

    assert_eq!(
        actions(&member).await?,
        [
            "account.updated",
            "sign_in.disabled",
            "two_factor.reset",
            "membership.removed",
            "membership.reactivated"
        ]
    );
    let reset = UserLog::query()
        .filter(UserLog::user_id.eq(member.id) & UserLog::action.eq("two_factor.reset"))
        .first()
        .await?
        .expect("logged");
    assert_eq!(reset.actor_id, Some(platform_admin.id));
    assert_eq!(reset.tenant_id, None);
    let updated = UserLog::query()
        .filter(UserLog::user_id.eq(member.id) & UserLog::action.eq("account.updated"))
        .first()
        .await?
        .expect("logged");
    assert_eq!(updated.details(), ["Name: Ada → Ada Lovelace"]);

    Ok(())
}
