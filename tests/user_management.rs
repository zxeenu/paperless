use app::models::{PermissionAssignment, PermissionName, Role, RoleAssignment, Tenant, TenantUser, User};
use app::testing::grant;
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
async fn managers_add_new_people_who_choose_their_own_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;

    let added = request(&app, "POST", "/users".into(), &tenant, &manager)
        .json(json!({ "name": "Ada Lovelace", "email": "Ada@Example.com" }))
        .await;
    added.assert_redirect();

    let user = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first()
        .await?
        .expect("the account was created");
    assert!(!user.is_platform_admin());
    assert!(TenantUser::is_member(tenant.id, user.id).await?);

    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].mailable().url.contains(&tenant.domain));

    // The page that added them gets the same link, to hand over directly.
    request(&app, "GET", "/users".into(), &tenant, &manager)
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .flash("password_reset_link", &sent[0].mailable().url);

    // Adding them again is refused.
    request(&app, "POST", "/users".into(), &tenant, &manager)
        .json(json!({ "name": "Ada", "email": "ada@example.com" }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn adding_someone_with_an_account_elsewhere_just_adds_them(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let existing = member_of(&elsewhere, User::factory().create().await?).await?;

    let added = request(&app, "POST", "/users".into(), &tenant, &manager)
        .json(json!({ "name": "Someone else", "email": existing.email }))
        .await;
    added.assert_redirect();

    assert!(TenantUser::is_member(tenant.id, existing.id).await?);
    assert_eq!(User::find_or_fail(existing.id).await?.name, existing.name);
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());
    request(&app, "GET", "/users".into(), &tenant, &manager)
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .missing_flash("password_reset_link");

    Ok(())
}

#[laravel::test]
async fn managers_only_change_accounts_that_belong_to_their_organization_alone(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let local = member_of(&tenant, User::factory().create().await?).await?;
    let shared = member_of(&tenant, User::factory().create().await?).await?;
    member_of(&elsewhere, shared.clone()).await?;
    let outsider = member_of(&elsewhere, User::factory().create().await?).await?;

    request(&app, "PATCH", format!("/users/{}", local.id), &tenant, &manager)
        .json(json!({ "name": "Renamed", "email": "Renamed@Example.com" }))
        .await
        .assert_redirect();
    let renamed = User::find_or_fail(local.id).await?;
    assert_eq!(
        (renamed.name.as_str(), renamed.email.as_str()),
        ("Renamed", "renamed@example.com")
    );

    request(&app, "PATCH", format!("/users/{}", local.id), &tenant, &manager)
        .json(json!({ "name": "Renamed", "email": shared.email }))
        .await
        .assert_unprocessable();

    request(&app, "PATCH", format!("/users/{}", shared.id), &tenant, &manager)
        .json(json!({ "name": "Hijacked", "email": shared.email }))
        .await
        .assert_forbidden();
    request(
        &app,
        "POST",
        format!("/users/{}/password-reset", shared.id),
        &tenant,
        &manager,
    )
    .await
    .assert_forbidden();
    request(&app, "PATCH", format!("/users/{}", outsider.id), &tenant, &manager)
        .json(json!({ "name": "Hijacked", "email": outsider.email }))
        .await
        .assert_not_found();

    let reset = request(
        &app,
        "POST",
        format!("/users/{}/password-reset", local.id),
        &tenant,
        &manager,
    )
    .await;
    reset.assert_redirect();
    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    request(&app, "GET", "/users".into(), &tenant, &manager)
        .with_cookies_from(&reset)
        .await
        .assert_inertia()
        .flash("password_reset_link", &sent[0].mailable().url);

    request(&app, "GET", "/users".into(), &tenant, &manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_manage_users", true);

    // Each row says whether the manager may change that account.
    for (user, can_update) in [(&local, true), (&shared, false)] {
        let email = User::find_or_fail(user.id).await?.email;
        request(&app, "GET", format!("/users?search={email}"), &tenant, &manager)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("users.0.id", user.id.to_string())
            .equals("users.0.can.update", can_update);
    }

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
    request(&app, "PATCH", format!("/users/{}", member.id), &tenant, &viewer)
        .json(json!({ "name": "Eve", "email": member.email }))
        .await
        .assert_forbidden();
    request(
        &app,
        "POST",
        format!("/users/{}/password-reset", member.id),
        &tenant,
        &viewer,
    )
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
async fn managers_create_password_links_to_send_themselves(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let member = member_of(&tenant, User::factory().create().await?).await?;
    let path = format!("/users/{}/password-reset-link", member.id);

    let created = request(&app, "POST", path.clone(), &tenant, &manager).await;
    created.assert_redirect();
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    let page = request(&app, "GET", "/users".into(), &tenant, &manager)
        .with_cookies_from(&created)
        .await;
    let link = page
        .assert_inertia()
        .page()
        .flash
        .get("password_reset_link")
        .and_then(|link| link.as_str())
        .expect("the page gets the link")
        .to_string();

    // Another within the minute isn't made.
    let again = request(&app, "POST", path.clone(), &tenant, &manager).await;
    again.assert_redirect();
    request(&app, "GET", "/users".into(), &tenant, &manager)
        .with_cookies_from(&again)
        .await
        .assert_inertia()
        .missing_flash("password_reset_link");

    // It's a working link on the organization's domain.
    let prefix = format!("http://{}/reset-password/", tenant.domain);
    let token = link
        .strip_prefix(&prefix)
        .and_then(|rest| rest.split('?').next())
        .unwrap_or_else(|| panic!("a reset link on the organization's domain: {link}"));
    app.post("/reset-password")
        .header("Host", &tenant.domain)
        .json(json!({
            "token": token,
            "email": member.email,
            "password": "a-new-password",
            "password_confirmation": "a-new-password",
        }))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn managers_are_told_a_disabled_member_needs_enabling_before_a_reset(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let disabled = member_of(&tenant, User::factory().disabled().create().await?).await?;

    for action in ["password-reset", "password-reset-link"] {
        let refused = request(
            &app,
            "POST",
            format!("/users/{}/{action}", disabled.id),
            &tenant,
            &manager,
        )
        .await;
        refused.assert_redirect();

        let page = request(&app, "GET", "/users".into(), &tenant, &manager)
            .with_cookies_from(&refused)
            .await;
        let inertia = page.assert_inertia();
        inertia.missing_flash("password_reset_link");
        let message = inertia.page().flash.get("message").expect("a message").to_string();
        assert!(message.contains("Contact support"), "{action}: {message}");
    }

    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

#[laravel::test]
async fn removed_members_are_listed_and_can_be_let_back_in(app: Application) -> laravel::Result<()> {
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

    // Added again by email, they're a member, not a former one.
    request(&app, "POST", "/users".into(), &tenant, &manager)
        .json(json!({ "name": former.name, "email": former.email }))
        .await
        .assert_redirect();
    request(&app, "GET", "/users/removed".into(), &tenant, &manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 0);

    Ok(())
}
