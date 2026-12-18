use app::models::{
    ConfigKey, DynamicPlatformConfig, DynamicTenantConfig, PermissionName, PlatformConfigKey, Tenant, TenantUser, User,
};
use app::testing::{grant, two_factor_code};
use app::two_factor::{self, TwoFactorNoticeEmail};
use laravel::mail;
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

async fn fresh(user: &User) -> laravel::Result<User> {
    User::find_or_fail(user.id).await
}

#[laravel::test]
async fn people_with_two_factor_sign_in_with_a_code_after_their_password(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().create().await?).await?;

    let password = app
        .post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    password.assert_redirect_to("/two-factor-challenge").assert_guest();

    app.get("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .with_cookies_from(&password)
        .await
        .assert_ok()
        .assert_inertia()
        .component("TwoFactorChallenge");

    app.post("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .with_cookies_from(&password)
        .json(json!({ "code": "000000" }))
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    app.post("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .with_cookies_from(&password)
        .json(json!({ "code": two_factor_code(&user, 0) }))
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_code_works_only_once(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().create().await?).await?;
    let code = two_factor_code(&user, 0);

    for expected_to_work in [true, false] {
        let password = app
            .post("/login")
            .header("Host", &tenant.domain)
            .json(json!({ "email": user.email, "password": "password" }))
            .await;
        let challenged = app
            .post("/two-factor-challenge")
            .header("Host", &tenant.domain)
            .with_cookies_from(&password)
            .json(json!({ "code": code }))
            .await;

        if expected_to_work {
            challenged.assert_authenticated_as(&user);
        } else {
            challenged.assert_invalid(&["code"]).assert_guest();
        }
    }

    Ok(())
}

#[laravel::test]
async fn the_code_step_needs_the_password_step_first(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .await
        .assert_redirect_to("/login");
    app.post("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .json(json!({ "code": "123456" }))
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guessing_codes_is_throttled(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().create().await?).await?;
    let password = app
        .post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": user.email, "password": "password" }))
        .await;

    for _ in 0..5 {
        app.post("/two-factor-challenge")
            .header("Host", &tenant.domain)
            .with_cookies_from(&password)
            .json(json!({ "code": "000000" }))
            .await
            .assert_invalid(&["code"]);
    }

    // Even the right code waits now.
    app.post("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .with_cookies_from(&password)
        .json(json!({ "code": two_factor_code(&user, 0) }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guessing_codes_for_long_stops_and_tells_the_person_once(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().create().await?).await?;
    let password = app
        .post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    let guess = || {
        app.post("/two-factor-challenge")
            .header("Host", &tenant.domain)
            .with_cookies_from(&password)
            .json(json!({ "code": "000000" }))
    };

    for _ in 0..2 {
        for _ in 0..5 {
            guess().await.assert_invalid(&["code"]);
        }
        app.travel(1.minutes());
    }

    // A minute later they'd have more tries, but not this hour.
    guess().await.assert_status(StatusCode::TOO_MANY_REQUESTS);
    app.travel(6.minutes());
    guess().await.assert_invalid(&["code"]);
    guess().await.assert_status(StatusCode::TOO_MANY_REQUESTS);

    let sent = mail.queued::<TwoFactorNoticeEmail>();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].mailable().headline, "Someone is entering wrong sign-in codes");

    Ok(())
}

#[laravel::test]
async fn a_code_read_before_it_was_used_elsewhere_is_refused(_app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    let (codes, hashed) = two_factor::new_recovery_codes();
    user.update().two_factor_recovery_codes(Some(hashed)).await?;
    // Two requests that read the person at the same moment.
    let (mut first, mut second) = (fresh(&user).await?, fresh(&user).await?);

    let code = two_factor_code(&user, 0);
    assert!(two_factor::use_code(&mut first, &code).await?);
    assert!(!two_factor::use_code(&mut second, &code).await?);

    assert!(two_factor::use_recovery_code(&mut first, &codes[0]).await?);
    assert!(!two_factor::use_recovery_code(&mut second, &codes[0]).await?);
    // Nor does using another code bring the first back.
    assert!(two_factor::use_recovery_code(&mut second, &codes[1]).await?);
    assert_eq!(two_factor::recovery_codes_left(&fresh(&user).await?), 8);

    Ok(())
}

#[laravel::test]
async fn a_recovery_code_signs_in_once_and_tells_the_person(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let mut user = member_of(&tenant, User::factory().create().await?).await?;
    let (codes, hashed) = two_factor::new_recovery_codes();
    user.update().two_factor_recovery_codes(Some(hashed)).await?;

    for expected_to_work in [true, false] {
        let password = app
            .post("/login")
            .header("Host", &tenant.domain)
            .json(json!({ "email": user.email, "password": "password" }))
            .await;
        let challenged = app
            .post("/two-factor-challenge")
            .header("Host", &tenant.domain)
            .with_cookies_from(&password)
            // Typed loosely: capitals and a space for the dash still match.
            .json(json!({ "recovery_code": codes[0].to_uppercase().replace('-', " ") }))
            .await;

        if expected_to_work {
            challenged.assert_authenticated_as(&user);
        } else {
            challenged.assert_invalid(&["recovery_code"]).assert_guest();
        }
    }

    assert_eq!(two_factor::recovery_codes_left(&fresh(&user).await?), 9);
    let sent = mail.queued::<TwoFactorNoticeEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].mailable().message.contains("9 left"));

    Ok(())
}

#[laravel::test]
async fn people_set_up_two_factor_with_a_first_code(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    let as_user =
        |request: laravel::testing::TestRequest, who: &User| request.header("Host", &tenant.domain).acting_as(who);

    as_user(app.post("/settings/two-factor"), &user)
        .json(json!({ "current_password": "wrong" }))
        .await
        .assert_invalid(&["current_password"]);
    as_user(app.post("/settings/two-factor"), &user)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_redirect();

    let pending = fresh(&user).await?;
    assert!(pending.two_factor_secret.is_some());
    assert!(!pending.has_two_factor());
    as_user(app.get("/settings/two-factor"), &pending)
        .await
        .assert_inertia()
        .component("Settings/TwoFactor")
        .equals("enabled", false)
        .equals(
            "setup.secret",
            pending
                .two_factor_secret
                .as_deref()
                .map(String::as_str)
                .unwrap_or_default(),
        );

    as_user(app.post("/settings/two-factor/confirmation"), &pending)
        .json(json!({ "code": "000000" }))
        .await
        .assert_invalid(&["code"]);
    as_user(app.post("/settings/two-factor/confirmation"), &pending)
        .json(json!({ "code": two_factor_code(&pending, 0) }))
        .await
        .assert_redirect();

    let on = fresh(&user).await?;
    assert!(on.has_two_factor());
    assert_eq!(two_factor::recovery_codes_left(&on), two_factor::RECOVERY_CODE_COUNT);
    assert_eq!(mail.queued::<TwoFactorNoticeEmail>().len(), 1);

    // Off again, with the password, where it isn't required.
    as_user(app.delete("/settings/two-factor"), &on)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_redirect();
    assert!(!fresh(&user).await?.has_two_factor());
    assert!(fresh(&user).await?.two_factor_secret.is_none());

    Ok(())
}

#[laravel::test]
async fn privileged_members_and_platform_admins_must_set_it_up_first(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    let manager = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    grant(tenant.id, &manager, PermissionName::ManageUsers).await?;
    let admin = User::factory().admin().without_two_factor().create().await?;

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_ok();
    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect_to("/settings/two-factor");
    app.get("/platform/users")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect_to("/settings/two-factor");

    // The setup page itself, and signing out, stay open.
    app.get("/settings/two-factor")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("TwoFactorRequired")
        .equals("required", true);
    app.post("/logout")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn organizations_can_require_it_of_everyone(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    let other = Tenant::factory().create().await?;
    member_of(&other, member.clone()).await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::RequireTwoFactor, json!(true), member.id).await?;

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_redirect_to("/settings/two-factor");
    app.get("/dashboard")
        .header("Host", &other.domain)
        .acting_as(&member)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn it_cant_be_turned_off_where_its_required(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &manager, PermissionName::ManageRoles).await?;

    app.delete("/settings/two-factor")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_status(StatusCode::CONFLICT);
    assert!(fresh(&manager).await?.has_two_factor());

    Ok(())
}

#[laravel::test]
async fn platform_admins_reset_anyones_but_another_admins(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let other_admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    let reset = |target: &User| {
        app.delete(format!("/platform/users/{}/two-factor", target.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
    };
    reset(&admin).await.assert_forbidden();
    reset(&other_admin).await.assert_forbidden();
    reset(&user).await.assert_redirect();
    assert!(!fresh(&user).await?.has_two_factor());

    // A platform admin's is reset on the server.
    app.command(&format!("user:reset-two-factor {}", other_admin.email))
        .await
        .assert_successful();
    assert!(!fresh(&other_admin).await?.has_two_factor());

    Ok(())
}

#[laravel::test]
async fn the_platform_exempts_shared_accounts_by_email(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let demo = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    grant(tenant.id, &demo, PermissionName::ManageUsers).await?;
    let other = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    grant(tenant.id, &other, PermissionName::ManageUsers).await?;

    app.command("settings:set two_factor_exempt_emails not-an-email")
        .await
        .assert_failed();
    DynamicPlatformConfig::set(
        PlatformConfigKey::TwoFactorExemptEmails,
        json!(format!("someone@example.com, {}", demo.email.to_uppercase())),
        None,
    )
    .await?;

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&demo)
        .await
        .assert_ok();
    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&other)
        .await
        .assert_redirect_to("/settings/two-factor");

    // A shared account can't be locked to one person's phone.
    app.post("/settings/two-factor")
        .header("Host", &tenant.domain)
        .acting_as(&demo)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_status(StatusCode::CONFLICT);

    Ok(())
}

#[laravel::test]
async fn running_out_of_recovery_codes_is_warned_about(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mut user = member_of(&tenant, User::factory().create().await?).await?;
    let (codes, hashed) = two_factor::new_recovery_codes();
    user.update()
        .two_factor_recovery_codes(Some(hashed[..3].to_vec()))
        .await?;

    let settings = |user: &User| app.get("/settings").header("Host", &tenant.domain).acting_as(user);
    settings(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("few_recovery_codes", serde_json::Value::Null);

    let password = app
        .post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": user.email, "password": "password" }))
        .await;
    let signed_in = app
        .post("/two-factor-challenge")
        .header("Host", &tenant.domain)
        .with_cookies_from(&password)
        .json(json!({ "recovery_code": codes[0] }))
        .await;
    signed_in.assert_authenticated_as(&user);

    // Two left: the first page after signing in says so, and so do the settings pages.
    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .with_cookies_from(&signed_in)
        .acting_as(&user)
        .await
        .assert_inertia()
        .flash("message.type", "warning");
    let user = fresh(&user).await?;
    settings(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "few_recovery_codes",
            "You have 2 recovery codes left. Make new ones under Settings → Security, so losing your phone doesn't lock you out.",
        );
    app.get("/settings/two-factor")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has("few_recovery_codes");

    Ok(())
}

#[laravel::test]
async fn granting_a_privileged_permission_says_two_factor_will_be_needed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &manager, PermissionName::ManageAccess).await?;
    let without = member_of(&tenant, User::factory().without_two_factor().create().await?).await?;
    let with = member_of(&tenant, User::factory().create().await?).await?;
    app::testing::allow(tenant.id, &[PermissionName::ManageRoles, PermissionName::ViewUsers]).await?;

    let give = |user: &User, permission: &str| {
        app.post(format!("/users/{}/permission-assignments", user.id))
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .json(json!({ "permission": permission }))
    };

    let response = give(&without, "roles.manage").await;
    response.assert_redirect();
    app.get(format!("/users/{}/access", without.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .flash("message.type", "warning")
        .equals("access.would_set_up_two_factor", true);

    for (user, permission) in [(&with, "roles.manage"), (&without, "users.view")] {
        let response = give(user, permission).await;
        response.assert_redirect();
        app.get(format!("/users/{}/access", user.id))
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .with_cookies_from(&response)
            .await
            .assert_inertia()
            .flash("message.type", "info");
    }

    Ok(())
}
