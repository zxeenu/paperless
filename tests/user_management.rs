// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::http::invitations::InvitationEmail;
use app::models::{PermissionAssignment, PermissionName, Role, RoleAssignment, Tenant, TenantUser, User};
use app::testing::{accept_last_invitation, grant};
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::json;

async fn member_of(tenant: &Tenant, user: User) -> laravel::Result<User> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn user_manager(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_of(tenant, User::factory().create().await?).await?;
    grant(tenant.id, &user, PermissionName::ViewUsers).await?;
    grant(tenant.id, &user, PermissionName::ManageUsers).await?;

    Ok(user)
}

fn request(app: &Application, method: &str, path: String, tenant: &Tenant, user: &User) -> TestRequest {
    let request = match method {
        "POST" => app.post(path),
        "PATCH" => app.patch(path),
        "DELETE" => app.delete(path),
        _ => app.get(path),
    };

    request.header("Host", &tenant.domain).acting_as(user)
}

#[laravel::test]
async fn someone_with_an_account_elsewhere_joins_only_by_accepting(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let existing = member_of(&elsewhere, User::factory().create().await?).await?;

    let added = request(&app, "POST", "/users".into(), &tenant, &manager)
        .json(json!({ "email": existing.email }))
        .await;
    added.assert_redirect();

    assert!(!TenantUser::is_member(tenant.id, existing.id).await?);
    let sent = mail.queued::<InvitationEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].has_to(&existing.email));
    let token = sent[0].mailable().url.rsplit('/').next().unwrap().to_string();
    // The inviter is told the same as for a new email.
    request(&app, "GET", "/users".into(), &tenant, &manager)
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .has_count("invitations", 1)
        .missing_flash("invitation_link");

    // The link alone doesn't prove it's them.
    let accept = |body: serde_json::Value| {
        app.post(format!("/invitations/{token}"))
            .header("Host", &tenant.domain)
            .json(body)
    };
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
    request(&app, "POST", "/users".into(), &tenant, &manager)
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
    let member = member_of(&tenant, User::factory().create().await?).await?;

    // Not even someone who manages users, and not only for members with more access than them.
    for (method, path) in [
        ("PATCH", ""),
        ("POST", "/password-reset"),
        ("POST", "/password-reset-link"),
        ("DELETE", "/two-factor"),
    ] {
        request(&app, method, format!("/users/{}{path}", member.id), &tenant, &manager)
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
    let member = member_of(&tenant, User::factory().create().await?).await?;
    let role = Role::factory().for_tenant(tenant.id).create().await?;
    role.ensure_assigned(member.id).await?;
    grant(tenant.id, &member, PermissionName::StartWorkflows).await?;
    let platform_admin = member_of(&tenant, User::factory().admin().create().await?).await?;

    request(
        &app,
        "DELETE",
        format!("/users/{}/membership", manager.id),
        &tenant,
        &manager,
    )
    .await
    .assert_status(409);
    request(
        &app,
        "DELETE",
        format!("/users/{}/membership", platform_admin.id),
        &tenant,
        &manager,
    )
    .await
    .assert_status(409);

    request(
        &app,
        "DELETE",
        format!("/users/{}/membership", member.id),
        &tenant,
        &manager,
    )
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
    let viewer = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &viewer, PermissionName::ViewUsers).await?;
    let member = member_of(&tenant, User::factory().create().await?).await?;

    request(&app, "GET", "/users".into(), &tenant, &viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_manage_users", false);
    request(&app, "POST", "/users".into(), &tenant, &viewer)
        .json(json!({ "name": "Eve", "email": "eve@example.com" }))
        .await
        .assert_forbidden();
    request(
        &app,
        "DELETE",
        format!("/users/{}/membership", member.id),
        &tenant,
        &viewer,
    )
    .await
    .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn removed_members_are_listed_and_get_their_access_back_by_accepting(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let member = member_of(&tenant, User::factory().create().await?).await?;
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

    request(
        &app,
        "DELETE",
        format!("/users/{}/membership", member.id),
        &tenant,
        &manager,
    )
    .await
    .assert_redirect();

    request(&app, "GET", "/users/removed".into(), &tenant, &manager)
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

    request(
        &app,
        "POST",
        format!("/users/{}/membership", member.id),
        &tenant,
        &manager,
    )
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
    request(&app, "GET", "/users/removed".into(), &tenant, &manager)
        .await
        .assert_inertia()
        .equals("users.0.invited", true);
    request(
        &app,
        "POST",
        format!("/users/{}/membership", member.id),
        &tenant,
        &manager,
    )
    .await
    .assert_status(409);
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

    request(&app, "GET", "/users/removed".into(), &tenant, &manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 0);
    request(
        &app,
        "POST",
        format!("/users/{}/membership", member.id),
        &tenant,
        &manager,
    )
    .await
    .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn only_former_members_are_reactivated_and_only_by_managers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let viewer = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &viewer, PermissionName::ViewUsers).await?;
    let stranger = User::factory().create().await?;
    let former = member_of(&tenant, User::factory().create().await?).await?;
    request(
        &app,
        "DELETE",
        format!("/users/{}/membership", former.id),
        &tenant,
        &manager,
    )
    .await
    .assert_redirect();

    // Someone never in the organization is added by email, not let back in.
    request(
        &app,
        "POST",
        format!("/users/{}/membership", stranger.id),
        &tenant,
        &manager,
    )
    .await
    .assert_status(404);

    request(&app, "GET", "/users/removed".into(), &tenant, &viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_reactivate", false);
    request(
        &app,
        "POST",
        format!("/users/{}/membership", former.id),
        &tenant,
        &viewer,
    )
    .await
    .assert_forbidden();

    // Invited again by email and accepting, they're a member, not a former one.
    let mail = mail::fake();
    request(&app, "POST", "/users".into(), &tenant, &manager)
        .json(json!({ "email": former.email }))
        .await
        .assert_redirect();
    accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_redirect_to("/login");
    request(&app, "GET", "/users/removed".into(), &tenant, &manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 0);

    Ok(())
}
