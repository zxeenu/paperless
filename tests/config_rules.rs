use app::models::{DynamicTenantConfig, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PLATFORM: &str = "platform.paperless.test";
const KEY: &str = "documents.per_page";

async fn manager_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    grant(tenant.id, &user, PermissionName::ManageOrganization).await?;

    Ok(user)
}

async fn per_page(tenant: &Tenant) -> laravel::Result<u64> {
    DynamicTenantConfig::documents_per_page(tenant.id).await
}

/// The organization choosing for itself.
async fn choose(app: &Application, tenant: &Tenant, manager: &User, value: Value) -> TestResponse {
    app.put(format!("/organization/configs/{KEY}"))
        .header("Host", &tenant.domain)
        .acting_as(manager)
        .json(json!({ "value": value }))
        .await
}

/// The platform's rule, for every organization or for `tenant` alone.
async fn rule(
    app: &Application,
    admin: &User,
    tenant: Option<&Tenant>,
    value: Value,
    overridable: bool,
) -> TestResponse {
    let path = match tenant {
        Some(tenant) => format!("/platform/tenants/{}/config-rules/{KEY}", tenant.id),
        None => format!("/platform/config-rules/{KEY}"),
    };

    app.put(path)
        .header("Host", PLATFORM)
        .acting_as(admin)
        .json(json!({ "value": value, "overridable": overridable }))
        .await
}

#[laravel::test]
async fn an_open_platform_rule_is_a_starting_value_organizations_can_change(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;

    rule(&app, &admin, None, json!(10), true).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 10);

    choose(&app, &acme, &manager, json!(40)).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 40);

    Ok(())
}

#[laravel::test]
async fn a_locked_platform_rule_decides_and_keeps_the_organizations_choice_for_later(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    choose(&app, &acme, &manager, json!(40)).await.assert_redirect();

    rule(&app, &admin, None, json!(10), false).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 10);

    choose(&app, &acme, &manager, json!(60)).await.assert_status(409);
    app.delete(format!("/organization/configs/{KEY}"))
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_status(409);

    app.get("/organization")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("configs.2.key", KEY)
        .equals("configs.2.value", 10)
        .equals("configs.2.decided_by", "platform")
        .equals("configs.2.organization_may_change", false);

    // Taking the rule away brings the organization's own choice back.
    app.delete(format!("/platform/config-rules/{KEY}"))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(per_page(&acme).await?, 40);

    Ok(())
}

#[laravel::test]
async fn a_rule_for_one_organization_replaces_the_rule_for_every_organization(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let acme_manager = manager_of(&acme).await?;
    let globex_manager = manager_of(&globex).await?;

    rule(&app, &admin, None, json!(10), false).await.assert_redirect();
    rule(&app, &admin, Some(&acme), json!(75), true).await.assert_redirect();

    assert_eq!(per_page(&acme).await?, 75);
    assert_eq!(per_page(&globex).await?, 10);

    // Acme's own rule lets it choose; Globex is still locked.
    choose(&app, &acme, &acme_manager, json!(30)).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 30);
    choose(&app, &globex, &globex_manager, json!(30))
        .await
        .assert_status(409);

    // Locking Acme's rule decides it there.
    rule(&app, &admin, Some(&acme), json!(75), false)
        .await
        .assert_redirect();
    assert_eq!(per_page(&acme).await?, 75);

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("tenants.0.configs.2.key", KEY)
        .equals(
            "tenants.0.configs.2.inherited",
            json!({ "value": 10, "overridable": false }),
        );

    app.delete(format!("/platform/tenants/{}/config-rules/{KEY}", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(per_page(&acme).await?, 10);

    Ok(())
}

#[laravel::test]
async fn a_locked_rule_reaches_where_the_setting_is_used(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;

    app.put(format!(
        "/platform/tenants/{}/config-rules/login.hide_from_sign_in_emails",
        acme.id
    ))
    .header("Host", PLATFORM)
    .acting_as(&admin)
    .json(json!({ "value": true, "overridable": false }))
    .await
    .assert_redirect();

    assert!(app::tenancy::sign_in_organizations(&manager).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn rules_are_for_platform_admins_and_must_fit_the_setting(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;

    rule(&app, &manager, None, json!(10), false).await.assert_forbidden();
    rule(&app, &manager, Some(&acme), json!(10), false)
        .await
        .assert_forbidden();

    rule(&app, &admin, None, json!("ten"), false)
        .await
        .assert_status(422)
        .assert_invalid(&["value"]);
    app.put("/platform/config-rules/no.such.setting")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": 1, "overridable": true }))
        .await
        .assert_not_found();

    assert_eq!(per_page(&acme).await?, 25);

    app.get("/platform/settings")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("organization_configs.2.key", KEY)
        .equals("organization_configs.2.rule", Value::Null);

    Ok(())
}
