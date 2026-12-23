// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::features;
use app::models::{
    DynamicTenantConfig, Language, PermissionName, Role, RoleAssignment, Tenant, TenantAlias, TenantPermission,
    TenantUser, User, UserAlias,
};
use app::registration::RegistrationCodeEmail;
use laravel::testing::prelude::*;
use laravel::{feature, mail};
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

fn open_registration() {
    feature::fake(features::registration, true);
}

fn account() -> serde_json::Value {
    json!({
        "name": "Ada Lovelace",
        "email": "Ada@Northwind.Example.com",
        "password": "correct-horse-battery",
        "password_confirmation": "correct-horse-battery",
    })
}

#[laravel::test]
async fn registration_is_off_unless_enabled(app: Application) -> laravel::Result<()> {
    app.get("/register").header("Host", PLATFORM).await.assert_not_found();
    app.post("/register")
        .header("Host", PLATFORM)
        .json(account())
        .await
        .assert_not_found();

    app.get("/")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .component("Landing")
        .equals("registration_open", false);

    Ok(())
}

#[laravel::test]
async fn registration_happens_only_on_the_platform_domain(app: Application) -> laravel::Result<()> {
    open_registration();
    let tenant = Tenant::factory().create().await?;

    app.get("/register")
        .header("Host", &tenant.domain)
        .await
        .assert_not_found();
    app.get("/")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("registration_open", true)
        .equals("registering", serde_json::Value::Null);
    app.get("/register")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .component("Landing")
        .equals("registering.step", "account");

    Ok(())
}

#[laravel::test]
async fn people_sign_up_confirm_their_email_and_land_in_their_new_organization(
    app: Application,
) -> laravel::Result<()> {
    open_registration();
    let mail = mail::fake();

    let started = app.post("/register").header("Host", PLATFORM).json(account()).await;
    started.assert_redirect_to("/register/verification");

    // Nothing is saved until the organization is created.
    app.assert_database_missing("users", json!({ "email": "ada@northwind.example.com" }))
        .await;
    let sent = mail.queued::<RegistrationCodeEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].has_to("ada@northwind.example.com"));
    let code = sent[0].mailable().code.clone();

    app.get("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&started)
        .await
        .assert_inertia()
        .component("Landing")
        .equals("registering.step", "verify")
        .equals("registering.email", "ada@northwind.example.com");

    // The organization step waits for the code.
    app.get("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/register/verification");

    let wrong = if code == "000000" { "111111" } else { "000000" };
    let rejected = app
        .post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&started)
        .json(json!({ "code": wrong }))
        .await;
    rejected.assert_invalid(&["code"]);

    let verified = app
        .post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&rejected)
        .json(json!({ "code": code }))
        .await;
    verified.assert_redirect_to("/register/organization");

    let created = app
        .post("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .json(json!({ "name": "Northwind Traders" }))
        .await;
    created.assert_redirect();

    let domain = format!("northwind-traders.{PLATFORM}");
    let tenant = Tenant::query()
        .filter(Tenant::domain.eq(&domain))
        .first()
        .await?
        .expect("the organization was created");
    assert_eq!(tenant.name, "Northwind Traders");
    assert_eq!(tenant.slug, "northwind-traders");
    assert_eq!(TenantPermission::allowed(tenant.id).await?, PermissionName::ALL);

    let user = User::query()
        .filter(User::email.eq("ada@northwind.example.com"))
        .first()
        .await?
        .expect("the account was created");
    assert_eq!(user.name, "Ada Lovelace");
    assert!(user.email_verified_at.is_some());
    assert!(!user.is_platform_admin());
    assert!(TenantUser::is_member(tenant.id, user.id).await?);
    let admin_role = Role::admin(tenant.id).await?.expect("the Admin role was created");
    assert!(
        RoleAssignment::query()
            .filter(RoleAssignment::role_id.eq(admin_role.id) & RoleAssignment::user_id.eq(user.id))
            .exists()
            .await?
    );

    // A single-use link signs them in on their organization's own domain.
    let link = created
        .header("location")
        .expect("a link to the organization")
        .to_string();
    let path = link
        .strip_prefix(&format!("http://{domain}"))
        .unwrap_or_else(|| panic!("the link is on the organization's domain: {link}"))
        .to_string();
    assert!(path.starts_with("/register/handoff/"), "{path}");

    app.get(&path)
        .header("Host", &domain)
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);
    app.get(&path).header("Host", &domain).await.assert_not_found();

    // They can sign in with the password they chose.
    app.post("/login")
        .header("Host", &domain)
        .json(json!({ "email": "ada@northwind.example.com", "password": "correct-horse-battery" }))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn sign_ups_need_a_new_address_and_a_free_organization_name(app: Application) -> laravel::Result<()> {
    open_registration();
    let mail = mail::fake();
    User::factory()
        .state(|user, _| user.email("taken@example.com".to_string()))
        .create()
        .await?;
    Tenant::factory()
        .state(|tenant, _| tenant.slug("acme".to_string()))
        .create()
        .await?;

    let mut taken_email = account();
    taken_email["email"] = json!("Taken@Example.com");
    app.post("/register")
        .header("Host", PLATFORM)
        .json(taken_email)
        .await
        .assert_invalid(&["email"]);

    let started = app.post("/register").header("Host", PLATFORM).json(account()).await;
    let code = mail.queued::<RegistrationCodeEmail>()[0].mailable().code.clone();
    let verified = app
        .post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&started)
        .json(json!({ "code": code }))
        .await;

    for name in ["ACME", "www", "ab", "!!!"] {
        app.post("/register/organization")
            .header("Host", PLATFORM)
            .with_cookies_from(&verified)
            .json(json!({ "name": name }))
            .await
            .assert_invalid(&["name"]);
    }
    app.assert_database_count("tenants", 1).await;
    app.assert_database_missing("users", json!({ "email": "ada@northwind.example.com" }))
        .await;

    // The same check answers as people type.
    app.get("/register/subdomain?name=Acme")
        .header("Host", PLATFORM)
        .await
        .assert_ok()
        .assert_json(json!({
            "subdomain": "acme",
            "domain": format!("acme.{PLATFORM}"),
            "problem": "An organization already uses this name. Try another.",
        }));
    app.get("/register/subdomain?name=Northwind%20Traders")
        .header("Host", PLATFORM)
        .await
        .assert_ok()
        .assert_json(json!({
            "subdomain": "northwind-traders",
            "domain": format!("northwind-traders.{PLATFORM}"),
            "problem": null,
        }));

    Ok(())
}

#[laravel::test]
async fn too_many_wrong_codes_need_a_new_one(app: Application) -> laravel::Result<()> {
    open_registration();
    let mail = mail::fake();

    let mut response = app.post("/register").header("Host", PLATFORM).json(account()).await;
    let code = mail.queued::<RegistrationCodeEmail>()[0].mailable().code.clone();
    let wrong = if code == "000000" { "111111" } else { "000000" };

    for _ in 0..5 {
        response = app
            .post("/register/verification")
            .header("Host", PLATFORM)
            .with_cookies_from(&response)
            .json(json!({ "code": wrong }))
            .await;
        response.assert_invalid(&["code"]);
    }

    // Even the right code is refused now.
    response = app
        .post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&response)
        .json(json!({ "code": code }))
        .await;
    response.assert_invalid(&["code"]);

    // A new code works.
    response = app
        .post("/register/code")
        .header("Host", PLATFORM)
        .with_cookies_from(&response)
        .await;
    response.assert_redirect();
    let sent = mail.queued::<RegistrationCodeEmail>();
    assert_eq!(sent.len(), 2);
    let new_code = sent[1].mailable().code.clone();

    app.post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&response)
        .json(json!({ "code": new_code }))
        .await
        .assert_redirect_to("/register/organization");

    Ok(())
}

#[laravel::test]
async fn platform_admins_open_registration_from_the_features_page(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/platform/features/registration")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "active": true }))
        .await
        .assert_redirect();

    app.get("/register").header("Host", PLATFORM).await.assert_ok();

    Ok(())
}

/// A sign-up with its email confirmed, at the organization step.
async fn verified_sign_up(app: &Application) -> laravel::testing::TestResponse {
    let mail = mail::fake();
    let started = app.post("/register").header("Host", PLATFORM).json(account()).await;
    let code = mail.queued::<RegistrationCodeEmail>()[0].mailable().code.clone();

    app.post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&started)
        .json(json!({ "code": code }))
        .await
}

#[laravel::test]
async fn an_organization_working_in_dhivehi_starts_set_up_for_it(app: Application) -> laravel::Result<()> {
    open_registration();
    let verified = verified_sign_up(&app).await;
    let create = |body: serde_json::Value| {
        app.post("/register/organization")
            .header("Host", PLATFORM)
            .with_cookies_from(&verified)
            .json(body)
    };

    app.get("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .await
        .assert_inertia()
        .equals("registering.step", "organization")
        .equals("registering.dhivehi.code", "dv")
        .equals("registering.dhivehi.direction", "rtl");

    create(json!({ "name": "Northwind Traders", "dhivehi": true, "organization_name_dv": " " }))
        .await
        .assert_invalid_messages(&[
            ("organization_name_dv", "Enter the organization's name in Dhivehi."),
            ("your_name_dv", "Enter your name in Dhivehi."),
        ]);
    assert!(
        !Tenant::query()
            .filter(Tenant::slug.eq("northwind-traders"))
            .exists()
            .await?
    );

    create(json!({
        "name": "Northwind Traders",
        "dhivehi": true,
        "organization_name_dv": " ނޯތްވިންޑް ޓްރޭޑަރސް ",
        "your_name_dv": "އޭޑާ",
        "audit_trail_in_dhivehi": true,
        "notifications_in_dhivehi": false,
    }))
    .await
    .assert_redirect();

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("northwind-traders"))
        .first()
        .await?
        .expect("the organization was created");
    let user = User::query()
        .filter(User::email.eq("ada@northwind.example.com"))
        .first()
        .await?
        .expect("the account was created");
    assert_eq!(tenant.timezone, "Indian/Maldives");
    assert_eq!(DynamicTenantConfig::extra_languages(tenant.id).await?, ["dv"]);
    assert_eq!(
        DynamicTenantConfig::audit_trail_languages(tenant.id).await?,
        ["en", "dv"]
    );
    assert_eq!(DynamicTenantConfig::notification_language(tenant.id).await?, "en");
    assert_eq!(
        TenantAlias::scoped(tenant.id)
            .filter(TenantAlias::language_code.eq("dv"))
            .first()
            .await?
            .map(|alias| alias.name),
        Some("ނޯތްވިންޑް ޓްރޭޑަރސް".to_string())
    );
    assert_eq!(UserAlias::of(user.id).await?.get("dv").map(String::as_str), Some("އޭޑާ"));

    Ok(())
}

#[laravel::test]
async fn dhivehi_notifications_and_an_english_only_trail_can_be_chosen(app: Application) -> laravel::Result<()> {
    open_registration();
    let verified = verified_sign_up(&app).await;

    app.post("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .json(json!({
            "name": "Northwind Traders",
            "dhivehi": true,
            "organization_name_dv": "ނޯތްވިންޑް",
            "your_name_dv": "އޭޑާ",
            "audit_trail_in_dhivehi": false,
            "notifications_in_dhivehi": true,
        }))
        .await
        .assert_redirect();

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("northwind-traders"))
        .first()
        .await?
        .expect("the organization was created");
    assert_eq!(DynamicTenantConfig::audit_trail_languages(tenant.id).await?, ["en"]);
    assert_eq!(DynamicTenantConfig::notification_language(tenant.id).await?, "dv");

    Ok(())
}

#[laravel::test]
async fn dhivehi_is_offered_only_while_it_is_turned_on(app: Application) -> laravel::Result<()> {
    open_registration();
    Language::query()
        .filter(Language::code.eq("dv"))
        .update()
        .enabled(false)
        .await?;
    let verified = verified_sign_up(&app).await;

    app.get("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .await
        .assert_inertia()
        .equals("registering.dhivehi", serde_json::Value::Null);
    app.post("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .json(json!({
            "name": "Northwind Traders",
            "dhivehi": true,
            "organization_name_dv": "ނޯތްވިންޑް",
            "your_name_dv": "އޭޑާ",
        }))
        .await
        .assert_invalid(&["dhivehi"]);

    // Without it, nothing changes: English only, on UTC.
    app.post("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .json(json!({ "name": "Northwind Traders" }))
        .await
        .assert_redirect();
    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("northwind-traders"))
        .first()
        .await?
        .expect("the organization was created");
    assert_eq!(tenant.timezone, "UTC");
    assert!(DynamicTenantConfig::extra_languages(tenant.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn codes_tried_at_once_share_the_limit(app: Application) -> laravel::Result<()> {
    open_registration();
    let mail = mail::fake();

    let started = app.post("/register").header("Host", PLATFORM).json(account()).await;
    let code = mail.queued::<RegistrationCodeEmail>()[0].mailable().code.clone();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    let attempt = |code: &str| {
        app.post("/register/verification")
            .header("Host", PLATFORM)
            .with_cookies_from(&started)
            .json(json!({ "code": code }))
    };

    // Each is sent with the session as it was before any other, as simultaneous ones see it.
    for _ in 0..5 {
        attempt(wrong).await.assert_invalid(&["code"]);
    }
    attempt(&code).await.assert_invalid(&["code"]);

    Ok(())
}
