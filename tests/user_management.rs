// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::http::invitations::InvitationEmail;
use app::models::{PermissionAssignment, PermissionName, Role, RoleAssignment, Tenant, TenantUser, User};
use app::testing::{OnTenant, accept_last_invitation, grant, member_of, member_with};
use laravel::auth::ResetPasswordEmail;
use laravel::http::Method;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

async fn user_manager(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_with(tenant, &[PermissionName::ViewUsers, PermissionName::ManageUsers]).await?;

    Ok(user)
}

#[laravel::test]
async fn someone_with_an_account_elsewhere_joins_only_by_accepting(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let existing = member_of(&elsewhere).await?;

    let added = app
        .post("/users")
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({ "email": existing.email }))
        .await;
    added.assert_redirect();

    assert!(!TenantUser::is_member(tenant.id, existing.id).await?);
    let sent = mail.queued::<InvitationEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].has_to(&existing.email));
    let token = sent[0].mailable().url.rsplit('/').next().unwrap().to_string();
    // The inviter is told the same as for a new email.
    app.get("/users")
        .on(&tenant)
        .acting_as(&manager)
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .has_count("invitations", 1)
        .missing_flash("invitation_link");

    // The link alone doesn't prove it's them.
    let accept = |body: serde_json::Value| app.post(format!("/invitations/{token}")).on(&tenant).json(body);
    accept(json!({})).await.assert_invalid(&["current_password"]);
    accept(json!({ "current_password": "not-theirs" }))
        .await
        .assert_invalid(&["current_password"]);
    assert!(!TenantUser::is_member(tenant.id, existing.id).await?);

    accept(json!({ "current_password": "password" }))
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    assert!(TenantUser::is_member(tenant.id, existing.id).await?);
    assert_eq!(User::find_or_fail(existing.id).await?.name, existing.name);

    // Inviting a member is refused.
    app.post("/users")
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({ "email": existing.email }))
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn members_accounts_are_their_own(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let member = member_of(&tenant).await?;

    // Not even someone who manages users, and not only for members with more access than them.
    for (method, path) in [
        (Method::PATCH, ""),
        (Method::POST, "/password-reset"),
        (Method::POST, "/password-reset-link"),
        (Method::DELETE, "/two-factor"),
    ] {
        app.request(method, format!("/users/{}{path}", member.id))
            .on(&tenant)
            .acting_as(&manager)
            .json(json!({ "name": "Hijacked", "email": "hijacked@example.com" }))
            .await
            .assert_not_found();
    }

    let unchanged = User::find_or_fail(member.id).await?;
    assert_eq!((unchanged.name, unchanged.email), (member.name, member.email));
    assert!(unchanged.two_factor_confirmed_at.is_some());
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

#[laravel::test]
async fn removing_someone_deactivates_their_access_here(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let member = member_of(&tenant).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.ensure_assigned(member.id).await?;
    grant(tenant.id, &member, PermissionName::StartWorkflows).await?;
    let platform_admin = User::factory().admin().member_of(tenant.id).create().await?;

    app.delete(format!("/users/{}/membership", manager.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_conflict();
    app.delete(format!("/users/{}/membership", platform_admin.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_conflict();

    app.delete(format!("/users/{}/membership", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert!(!TenantUser::is_member(tenant.id, member.id).await?);
    assert!(User::find(member.id).await?.is_some());
    let active_roles = RoleAssignment::query()
        .filter(RoleAssignment::user_id.eq(member.id) & RoleAssignment::deactivated_at.is_null())
        .count()
        .await?;
    let active_grants = PermissionAssignment::query()
        .filter(PermissionAssignment::user_id.eq(member.id) & PermissionAssignment::deactivated_at.is_null())
        .count()
        .await?;
    assert_eq!((active_roles, active_grants), (0, 0));

    Ok(())
}

#[laravel::test]
async fn managing_users_needs_the_permission(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = member_with(&tenant, &[PermissionName::ViewUsers]).await?;
    let member = member_of(&tenant).await?;

    app.get("/users")
        .on(&tenant)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_manage_users", false);
    app.post("/users")
        .on(&tenant)
        .acting_as(&viewer)
        .json(json!({ "name": "Eve", "email": "eve@example.com" }))
        .await
        .assert_forbidden();
    app.delete(format!("/users/{}/membership", member.id))
        .on(&tenant)
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn removed_members_are_listed_and_get_their_access_back_by_accepting(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let member = member_of(&tenant).await?;
    let kept = Role::factory().for_tenant(tenant.id).create().await?;
    kept.ensure_assigned(member.id).await?;
    let lapsed = Role::factory().for_tenant(tenant.id).create().await?;
    lapsed.ensure_assigned(member.id).await?;
    RoleAssignment::query()
        .filter(RoleAssignment::user_id.eq(member.id) & RoleAssignment::role_id.eq(lapsed.id))
        .update()
        .deactivated_at(Some(laravel::now().timestamp()))
        .deactivated_by_user_id(Some(manager.id))
        .await?;
    grant(tenant.id, &member, PermissionName::StartWorkflows).await?;

    app.delete(format!("/users/{}/membership", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.get("/users/removed")
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Removed")
        .has_count("users", 1)
        .equals("users.0.id", member.id.to_string())
        .equals("users.0.removed_by", manager.name.clone())
        .equals("users.0.roles_to_restore", 1_u64)
        .equals("users.0.grants_to_restore", 1_u64)
        .equals("can_reactivate", true);

    app.post(format!("/users/{}/membership", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_redirect();

    // Nothing comes back until they accept, and they're invited once.
    assert!(!TenantUser::is_member(tenant.id, member.id).await?);
    assert!(
        !RoleAssignment::query()
            .filter(RoleAssignment::user_id.eq(member.id) & RoleAssignment::deactivated_at.is_null())
            .exists()
            .await?
    );
    app.get("/users/removed")
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("users.0.invited", true);
    app.post(format!("/users/{}/membership", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_conflict();
    accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_redirect_to("/login");

    assert!(TenantUser::is_member(tenant.id, member.id).await?);
    let active_roles = RoleAssignment::query()
        .filter(RoleAssignment::user_id.eq(member.id) & RoleAssignment::deactivated_at.is_null())
        .pluck(RoleAssignment::role_id)
        .await?;
    // Only what the removal switched off comes back.
    assert_eq!(active_roles, [kept.id]);
    let active_grants = PermissionAssignment::query()
        .filter(PermissionAssignment::user_id.eq(member.id) & PermissionAssignment::deactivated_at.is_null())
        .count()
        .await?;
    assert_eq!(active_grants, 1);

    app.get("/users/removed")
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 0);
    app.post(format!("/users/{}/membership", member.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_conflict();

    Ok(())
}

#[laravel::test]
async fn only_former_members_are_reactivated_and_only_by_managers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let viewer = member_with(&tenant, &[PermissionName::ViewUsers]).await?;
    let stranger = User::factory().create().await?;
    let former = member_of(&tenant).await?;
    app.delete(format!("/users/{}/membership", former.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_redirect();

    // Someone never in the organization is added by email, not let back in.
    app.post(format!("/users/{}/membership", stranger.id))
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_not_found();

    app.get("/users/removed")
        .on(&tenant)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_reactivate", false);
    app.post(format!("/users/{}/membership", former.id))
        .on(&tenant)
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    // Invited again by email and accepting, they're a member, not a former one.
    let mail = mail::fake();
    app.post("/users")
        .on(&tenant)
        .acting_as(&manager)
        .json(json!({ "email": former.email }))
        .await
        .assert_redirect();
    accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_redirect_to("/login");
    app.get("/users/removed")
        .on(&tenant)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 0);

    Ok(())
}
