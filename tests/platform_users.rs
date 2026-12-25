use app::http::email_changes::EmailChangedEmail;
use app::models::{PermissionName, Role, Tenant, TenantUser, User};
use app::testing::{join, member_of, two_factor_code};
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn without_two_factor(mut user: User) -> laravel::Result<User> {
    app::two_factor::turn_off(&mut user).await?;
    Ok(user)
}

#[laravel::test]
async fn platform_admins_see_every_user_on_the_platform_domain(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory()
        .state(|tenant, _| tenant.name("Acme"))
        .create()
        .await?;
    let globex = Tenant::factory()
        .state(|tenant, _| tenant.name("Globex"))
        .create()
        .await?;
    let ada = User::factory()
        .named("Ada")
        .member_of(acme.id)
        .member_of(globex.id)
        .create()
        .await?;
    User::factory().named("Grace").member_of(globex.id).create().await?;

    app.get("/platform/users")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Users/Index")
        .equals("total", 3_u64)
        .equals("users.0.name", "Ada")
        .equals(
            "users.0.tenants",
            json!([{ "name": "Acme", "admin": false }, { "name": "Globex", "admin": false }]),
        )
        .equals("on_platform", true);

    // Only platform admins, and only on the platform domain.
    app.get("/platform/users")
        .header("Host", PLATFORM)
        .acting_as(&ada)
        .await
        .assert_forbidden();
    app.get("/platform/users")
        .header("Host", &acme.domain)
        .acting_as(&admin)
        .await
        .assert_not_found();

    // On a tenant's domain, platform admins get a link to the platform.
    join(&acme, &admin).await?;
    app.get("/documents")
        .header("Host", &acme.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("on_platform", false)
        .equals("platform_url", format!("http://{PLATFORM}/platform/users"));

    Ok(())
}

#[laravel::test]
async fn platform_admins_edit_and_disable_users(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().named("Ada").member_of(tenant.id).create().await?;
    let other = User::factory().create().await?;

    let update = |user: &User, body: serde_json::Value| {
        app.patch(format!("/platform/users/{}", user.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(body)
    };

    update(
        &user,
        json!({ "name": "Ada L.", "email": other.email, "platform_admin": false, "disabled": false }),
    )
    .await
    .assert_invalid_messages(&[("email", "Another user already has this email address.")]);

    update(
        &user,
        json!({ "name": "Ada L.", "email": "ADA@example.com", "platform_admin": true, "disabled": true }),
    )
    .await
    .assert_redirect();

    let saved = User::find_or_fail(user.id).await?;
    assert_eq!(saved.name, "Ada L.");
    assert_eq!(saved.email, "ada@example.com");
    assert!(saved.is_platform_admin());
    assert_eq!(saved.disabled_by_user_id, Some(admin.id));
    // They're told at the address they had.
    let told = mail.queued::<EmailChangedEmail>();
    assert_eq!(told.len(), 1);
    assert!(told[0].has_to(&user.email));
    assert_eq!(told[0].mailable().new_email, "ada@example.com");

    update(
        &saved,
        json!({ "name": "Ada", "email": saved.email, "platform_admin": true, "disabled": true }),
    )
    .await
    .assert_redirect();
    assert_eq!(mail.queued::<EmailChangedEmail>().len(), 1);

    // A disabled user is signed out of the session they had, and can't sign back in.
    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&saved)
        .await
        .assert_forbidden();
    app.post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": "ada@example.com", "password": "password" }))
        .await
        .assert_unprocessable();

    // Admins can't lock themselves out.
    update(
        &admin,
        json!({ "name": admin.name, "email": admin.email, "platform_admin": false, "disabled": true }),
    )
    .await
    .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn platform_admins_manage_memberships_and_access_in_any_organization(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    app::testing::allow(acme.id, &PermissionName::ALL).await?;
    let globex = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    let role = Role::factory().for_tenant(acme.id).create().await?;
    role.sync_permissions(&[PermissionName::StartWorkflows], admin.id)
        .await?;
    let foreign_role = Role::factory().for_tenant(globex.id).create().await?;

    let post =
        |path: String, body: serde_json::Value| app.post(path).header("Host", PLATFORM).acting_as(&admin).json(body);

    // Access needs a membership first.
    post(
        format!("/platform/users/{}/role-assignments", user.id),
        json!({ "tenant_id": acme.id, "role_id": role.id }),
    )
    .await
    .assert_not_found();

    post(
        format!("/platform/tenants/{}/invitations", acme.id),
        json!({ "email": user.email }),
    )
    .await
    .assert_redirect();
    assert!(!TenantUser::is_member(acme.id, user.id).await?);
    app.get(format!("/platform/users/{}", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("memberships", 0)
        .has_count("invitations", 1)
        .equals("invitations.0.organization", acme.name.clone())
        .has_count("tenant_options", 1);
    post(
        format!("/platform/tenants/{}/invitations", acme.id),
        json!({ "email": user.email }),
    )
    .await
    .assert_unprocessable();
    app::testing::accept_last_invitation(&app, &mail, &acme.domain)
        .await
        .assert_redirect_to("/login");

    post(
        format!("/platform/users/{}/role-assignments", user.id),
        json!({ "tenant_id": acme.id, "role_id": foreign_role.id }),
    )
    .await
    .assert_unprocessable();
    post(
        format!("/platform/users/{}/role-assignments", user.id),
        json!({ "tenant_id": acme.id, "role_id": role.id }),
    )
    .await
    .assert_redirect();
    post(
        format!("/platform/users/{}/permission-assignments", user.id),
        json!({ "tenant_id": acme.id, "permission": "users.view" }),
    )
    .await
    .assert_redirect();

    assert_eq!(
        user.held_permissions(acme.id).await?,
        [PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );

    let page = app
        .get(format!("/platform/users/{}", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Platform/Users/Show")
        .has_count("memberships", 1)
        .equals("memberships.0.tenant.id", acme.id.to_string())
        .has_count("memberships.0.access.roles", 1)
        .equals("memberships.0.access.held", json!(["workflows.start", "users.view"]))
        .has_count("tenant_options", 1);

    let membership = TenantUser::query()
        .filter(TenantUser::user_id.eq(user.id))
        .first()
        .await?
        .expect("the membership exists");
    app.delete(format!("/platform/memberships/{}", membership.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(!TenantUser::is_member(acme.id, user.id).await?);

    // Their role and grant were switched off, so adding them back gives them nothing.
    post(
        format!("/platform/tenants/{}/invitations", acme.id),
        json!({ "email": user.email }),
    )
    .await
    .assert_redirect();
    app::testing::accept_last_invitation(&app, &mail, &acme.domain)
        .await
        .assert_redirect_to("/login");
    assert!(user.held_permissions(acme.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn platform_admins_impersonate_across_domains_with_a_single_use_link(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().named("Ada").member_of(tenant.id).create().await?;

    let started = app
        .post(format!("/platform/users/{}/impersonation", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "tenant_id": tenant.id }))
        .await;
    started.assert_redirect();

    let link = started.header("location").expect("a link to the tenant").to_string();
    let prefix = format!("http://{}/impersonation/handoff/", tenant.domain);
    assert!(link.starts_with(&prefix), "{link}");
    let path = link
        .trim_start_matches(&format!("http://{}", tenant.domain))
        .to_string();

    let landed = app.get(&path).header("Host", &tenant.domain).await;
    landed
        .assert_redirect_to("/")
        .assert_authenticated_as(&user)
        .assert_session_has("impersonator_id", admin.id.to_string());

    // The link works once.
    app.get(&path).header("Host", &tenant.domain).await.assert_not_found();

    // The page shows the impersonation, and stopping returns to the platform, signed out here.
    let page = app
        .get("/documents")
        .header("Host", &tenant.domain)
        .with_cookies_from(&landed)
        .await;
    page.assert_ok()
        .assert_inertia()
        .equals("impersonator_name", admin.name.as_str());

    let stopped = app
        .delete("/impersonation")
        .header("Host", &tenant.domain)
        .with_cookies_from(&page)
        .await;
    stopped
        .assert_redirect_to(format!("http://{PLATFORM}/platform/users/{}", user.id))
        .assert_guest();

    // A link can't be used on another organization's domain.
    let elsewhere = Tenant::factory().create().await?;
    let again = app
        .post(format!("/platform/users/{}/impersonation", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "tenant_id": tenant.id }))
        .await;
    let link = again.header("location").expect("a link").to_string();
    let path = link
        .trim_start_matches(&format!("http://{}", tenant.domain))
        .to_string();
    app.get(&path)
        .header("Host", &elsewhere.domain)
        .await
        .assert_not_found();

    // Only organizations the user belongs to.
    app.post(format!("/platform/users/{}/impersonation", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "tenant_id": elsewhere.id }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn platform_admins_send_password_reset_links_to_the_users_organization(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let user = User::factory()
        .without_two_factor()
        .member_of(tenant.id)
        .create()
        .await?;

    let sent = app
        .post(format!("/platform/users/{}/password-reset", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await;
    sent.assert_redirect();

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let reset = emails[0].mailable();

    // The admin's page gets the same link, to hand over directly.
    app.get(format!("/platform/users/{}", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .with_cookies_from(&sent)
        .await
        .assert_inertia()
        .flash("password_reset_link", &reset.url);
    assert!(
        reset
            .url
            .starts_with(&format!("http://{}/reset-password/", tenant.domain)),
        "{}",
        reset.url
    );

    app.get(format!("/reset-password/{}?email={}", reset.token, user.email))
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("ResetPassword");

    app.post("/reset-password")
        .header("Host", &tenant.domain)
        .json(json!({
            "token": reset.token,
            "email": user.email,
            "password": "a-new-password",
            "password_confirmation": "a-new-password",
        }))
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": user.email, "password": "a-new-password" }))
        .await
        .assert_redirect()
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn signing_in_on_the_platform_domain_opens_the_user_list(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().without_two_factor().create().await?;

    app.post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": admin.email, "password": "password" }))
        .await
        .assert_redirect_to("/platform/users");

    Ok(())
}

#[laravel::test]
async fn platform_admins_outside_the_organization_on_the_platform_domain_go_to_the_platform_pages(
    app: Application,
) -> laravel::Result<()> {
    Tenant::factory()
        .state(|tenant, _| tenant.domain(PLATFORM))
        .create()
        .await?;
    let admin = User::factory().admin().create().await?;

    let password = app
        .post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": admin.email, "password": "password" }))
        .await;
    app.post("/two-factor-challenge")
        .header("Host", PLATFORM)
        .with_cookies_from(&password)
        .json(json!({ "code": two_factor_code(&admin, 0) }))
        .await
        .assert_redirect_to("/platform/users");

    Ok(())
}

#[laravel::test]
async fn a_tenant_on_the_platform_domain_keeps_its_own_pages(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory()
        .state(|tenant, _| tenant.domain(PLATFORM))
        .create()
        .await?;
    let admin = User::factory().admin().member_of(tenant.id).create().await?;
    let user = without_two_factor(User::factory().named("Ada").member_of(tenant.id).create().await?).await?;

    // Members sign in to their dashboard, and see the organization's pages.
    app.post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_redirect_to("/dashboard");
    app.get("/documents")
        .header("Host", PLATFORM)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("on_platform", false)
        .equals("platform_url", serde_json::Value::Null);

    // Platform admins see the organization too, with the platform pages beside it.
    let password = app
        .post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": admin.email, "password": "password" }))
        .await;
    password.assert_redirect_to("/two-factor-challenge");
    app.post("/two-factor-challenge")
        .header("Host", PLATFORM)
        .with_cookies_from(&password)
        .json(json!({ "code": two_factor_code(&admin, 0) }))
        .await
        .assert_redirect_to("/dashboard");
    app.get("/documents")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("on_platform", false)
        .equals("platform_url", format!("http://{PLATFORM}/platform/users"));

    // Impersonating here looks like the user's own session, and stopping switches back.
    let started = app
        .post(format!("/platform/users/{}/impersonation", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "tenant_id": tenant.id }))
        .await;
    let link = started.header("location").expect("a link").to_string();
    let path = link.trim_start_matches(&format!("http://{PLATFORM}")).to_string();
    let landed = app.get(&path).header("Host", PLATFORM).await;
    landed.assert_authenticated_as(&user);

    let page = app
        .get("/documents")
        .header("Host", PLATFORM)
        .with_cookies_from(&landed)
        .await;
    page.assert_ok()
        .assert_inertia()
        .equals("on_platform", false)
        .equals("impersonator_name", admin.name.as_str());

    app.delete("/impersonation")
        .header("Host", PLATFORM)
        .with_cookies_from(&page)
        .await
        .assert_redirect_to(format!("http://{PLATFORM}/platform/users/{}", user.id))
        .assert_authenticated_as(&admin);

    Ok(())
}

#[laravel::test]
async fn the_list_shows_and_filters_organization_admins(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let ada = member_of(&acme).await?;
    join(&globex, &ada).await?;
    Role::ensure_admin(acme.id).await?.ensure_assigned(ada.id).await?;
    let bob = member_of(&acme).await?;
    let globex_admin = member_of(&globex).await?;
    Role::ensure_admin(globex.id)
        .await?
        .ensure_assigned(globex_admin.id)
        .await?;
    let names = {
        let mut names = [acme.name.clone(), globex.name.clone()];
        names.sort();
        names
    };

    let page = app
        .get(format!("/platform/users?search={}", ada.email))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await;
    let page = page.assert_ok().assert_inertia();
    for (index, name) in names.iter().enumerate() {
        page.equals(&format!("users.0.tenants.{index}.name"), name.as_str())
            .equals(&format!("users.0.tenants.{index}.admin"), *name == acme.name);
    }

    app.get(format!("/platform/users?admins=true&tenant_id={}", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("users", 1)
        .equals("users.0.id", ada.id.to_string());

    // Ada and Globex's admin, not Bob or the platform admin.
    app.get("/platform/users?admins=1")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("users", 2);
    let _ = bob;

    Ok(())
}

#[laravel::test]
async fn users_can_be_filtered_by_organization(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let member = member_of(&acme).await?;
    User::factory().create().await?;

    app.get(format!("/platform/users?tenant_id={}", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("users", 1)
        .equals("users.0.id", member.id.to_string())
        .equals("filters.tenant_id", acme.id.to_string());

    Ok(())
}

#[laravel::test]
async fn platform_admins_create_password_links_without_emailing_them(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let created = app
        .post(format!("/platform/users/{}/password-reset-link", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await;
    created.assert_redirect();
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    let page = app
        .get(format!("/platform/users/{}", user.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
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
    assert!(
        link.starts_with(&format!("http://{}/reset-password/", tenant.domain)),
        "{link}"
    );

    Ok(())
}

#[laravel::test]
async fn platform_admins_are_told_why_a_reset_link_would_be_no_use(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let loner = User::factory().create().await?;
    let disabled = User::factory().disabled().member_of(tenant.id).create().await?;

    for (user, reason) in [
        (&loner, "doesn't belong to any organization"),
        (&disabled, "account is disabled"),
    ] {
        for action in ["password-reset", "password-reset-link"] {
            let refused = app
                .post(format!("/platform/users/{}/{action}", user.id))
                .header("Host", PLATFORM)
                .acting_as(&admin)
                .await;
            refused.assert_redirect();

            let page = app
                .get(format!("/platform/users/{}", user.id))
                .header("Host", PLATFORM)
                .acting_as(&admin)
                .with_cookies_from(&refused)
                .await;
            let inertia = page.assert_inertia();
            inertia.missing_flash("password_reset_link");
            let message = inertia.page().flash.get("message").expect("a message").to_string();
            assert!(message.contains(reason), "{action} for {}: {message}", user.name);
        }
    }

    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

#[laravel::test]
async fn local_tools_are_never_linked_outside_local_development(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/platform/users")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("local_tools", json!([]));

    Ok(())
}

#[laravel::test]
async fn the_test_error_exists_only_in_local_development(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    for path in ["/platform/test-error", "/platform/test-error?panic=true"] {
        app.get(path)
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .await
            .assert_not_found();
    }

    Ok(())
}
