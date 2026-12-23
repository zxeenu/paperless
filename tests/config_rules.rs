use app::models::{ConfigKey, DynamicTenantConfig, PermissionName, Tenant, User};
use app::testing::member_with;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PLATFORM: &str = "platform.paperless.test";
const KEY: &str = "documents.per_page";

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
    let manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;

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
    let manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;
    choose(&app, &acme, &manager, json!(40)).await.assert_redirect();

    rule(&app, &admin, None, json!(10), false).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 10);

    choose(&app, &acme, &manager, json!(60)).await.assert_conflict();
    app.delete(format!("/organization/configs/{KEY}"))
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_conflict();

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
    let acme_manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;
    let globex_manager = member_with(&globex, &[PermissionName::ManageOrganization]).await?;

    rule(&app, &admin, None, json!(10), false).await.assert_redirect();
    rule(&app, &admin, Some(&acme), json!(75), true).await.assert_redirect();

    assert_eq!(per_page(&acme).await?, 75);
    assert_eq!(per_page(&globex).await?, 10);

    // Acme's own rule lets it choose; Globex is still locked.
    choose(&app, &acme, &acme_manager, json!(30)).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 30);
    choose(&app, &globex, &globex_manager, json!(30))
        .await
        .assert_conflict();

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
            json!({ "value": 10, "overridable": false, "hidden": false }),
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
    let manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;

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
    let manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;

    rule(&app, &manager, None, json!(10), false).await.assert_forbidden();
    rule(&app, &manager, Some(&acme), json!(10), false)
        .await
        .assert_forbidden();

    rule(&app, &admin, None, json!("ten"), false)
        .await
        .assert_unprocessable()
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

/// The platform's rule hiding the setting, for every organization or for `tenant` alone.
async fn hide(app: &Application, admin: &User, tenant: Option<&Tenant>, value: Value) -> TestResponse {
    let path = match tenant {
        Some(tenant) => format!("/platform/tenants/{}/config-rules/{KEY}", tenant.id),
        None => format!("/platform/config-rules/{KEY}"),
    };

    app.put(path)
        .header("Host", PLATFORM)
        .acting_as(admin)
        .json(json!({ "value": value, "overridable": true, "hidden": true }))
        .await
}

/// Whether the organization's own settings page lists the setting.
async fn listed(app: &Application, tenant: &Tenant, manager: &User) -> bool {
    let mut listed = false;
    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(manager)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("configs", |configs: Vec<Value>| {
            listed = configs.iter().any(|config| config["key"] == KEY);
            true
        });

    listed
}

#[laravel::test]
async fn a_hidden_setting_applies_but_organizations_dont_see_or_change_it(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;
    assert!(listed(&app, &acme, &manager).await);

    // Hidden implies locked, even when sent as changeable.
    hide(&app, &admin, None, json!(10)).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 10);
    assert!(!listed(&app, &acme, &manager).await);

    choose(&app, &acme, &manager, json!(40)).await.assert_not_found();
    app.delete(format!("/organization/configs/{KEY}"))
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_not_found();
    assert_eq!(per_page(&acme).await?, 10);

    let resolved = DynamicTenantConfig::resolved(acme.id, ConfigKey::DocumentsPerPage).await?;
    assert!(resolved.hidden && !resolved.organization_may_change);

    Ok(())
}

#[laravel::test]
async fn one_organization_can_be_shown_a_setting_hidden_from_the_rest(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let (acme_manager, globex_manager) = (
        member_with(&acme, &[PermissionName::ManageOrganization]).await?,
        member_with(&globex, &[PermissionName::ManageOrganization]).await?,
    );

    hide(&app, &admin, None, json!(10)).await.assert_redirect();
    rule(&app, &admin, Some(&acme), json!(10), true).await.assert_redirect();

    assert!(listed(&app, &acme, &acme_manager).await);
    choose(&app, &acme, &acme_manager, json!(30)).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 30);

    assert!(!listed(&app, &globex, &globex_manager).await);
    choose(&app, &globex, &globex_manager, json!(30))
        .await
        .assert_not_found();

    // And the other way round: hidden from one organization alone.
    hide(&app, &admin, Some(&acme), json!(50)).await.assert_redirect();
    assert_eq!(per_page(&acme).await?, 50);
    assert!(!listed(&app, &acme, &acme_manager).await);

    Ok(())
}

#[laravel::test]
async fn the_platforms_settings_page_shows_each_setting_in_every_organization(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory()
        .state(|tenant, _| tenant.name("Acme"))
        .create()
        .await?;
    let globex = Tenant::factory()
        .state(|tenant, _| tenant.name("Globex"))
        .create()
        .await?;
    let globex_manager = member_with(&globex, &[PermissionName::ManageOrganization]).await?;

    hide(&app, &admin, Some(&acme), json!(50)).await.assert_redirect();
    choose(&app, &globex, &globex_manager, json!(40))
        .await
        .assert_redirect();

    let platform_tenants = Tenant::query().count().await? as usize;
    app.get("/platform/settings")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("across_organizations.2.key", KEY)
        .has_count("across_organizations.2.organizations", platform_tenants)
        .satisfies("across_organizations.2.organizations", |organizations: Vec<Value>| {
            let row = |name: &str| {
                organizations
                    .iter()
                    .find(|row| row["tenant"]["name"] == name)
                    .cloned()
                    .unwrap_or_default()
            };
            let (acme, globex) = (row("Acme"), row("Globex"));

            acme["resolved"]
                == json!({
                    "value": 50,
                    "decided_by": "platform_for_organization",
                    "organization_may_change": false,
                    "hidden": true,
                })
                && acme["rule"] == json!({ "value": 50, "overridable": false, "hidden": true })
                && globex["resolved"]["value"] == 40
                && globex["resolved"]["decided_by"] == "organization"
                && globex["rule"].is_null()
        });

    Ok(())
}
