use app::models::{FeatureChange, Tenant, User};
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn admin_named(name: &str) -> laravel::Result<User> {
    let name = name.to_string();
    User::factory()
        .admin()
        .state(move |user, _| user.name(name.clone()))
        .create()
        .await
}

async fn organization(name: &str) -> laravel::Result<Tenant> {
    let name = name.to_string();
    Tenant::factory()
        .state(move |tenant, _| tenant.name(name.clone()))
        .create()
        .await
}

#[laravel::test]
async fn platform_admins_switch_app_wide_features(app: Application) -> laravel::Result<()> {
    let admin = admin_named("Ada").await?;

    app.put("/platform/features/ops_telegram")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "active": true }))
        .await
        .assert_redirect();

    app.get("/platform/features")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Features/Index")
        .equals("app_wide.0.name", "ops_telegram")
        .equals("app_wide.0.label", "Ops reports on Telegram")
        .equals("app_wide.0.active", true)
        .equals("app_wide.0.last_change.by_name", "Ada")
        .equals("recent_changes.0.feature_label", "Ops reports on Telegram")
        .equals("recent_changes.0.active", true)
        .equals("recent_changes.0.by_name", "Ada");

    app.travel(1.minutes());
    app.command("feature:disable ops_telegram").await.assert_successful();

    app.get("/platform/features")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("app_wide.0.active", false)
        .equals("recent_changes.0.active", false)
        .equals("recent_changes.0.by_name", serde_json::Value::Null)
        .equals("recent_changes.1.by_name", "Ada");

    Ok(())
}

#[laravel::test]
async fn platform_admins_switch_a_feature_for_one_organization(app: Application) -> laravel::Result<()> {
    let admin = admin_named("Ada").await?;
    let acme = organization("Acme").await?;
    organization("Globex").await?;

    app.put(format!("/platform/tenants/{}/features/telegram_notifications", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "active": true }))
        .await
        .assert_redirect();

    app.get("/platform/features")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("per_organization.0.name", "telegram_notifications")
        .equals("per_organization.0.organizations.0.tenant.name", "Acme")
        .equals("per_organization.0.organizations.0.active", true)
        .equals("per_organization.0.organizations.1.tenant.name", "Globex")
        .equals("per_organization.0.organizations.1.active", false)
        .equals("recent_changes.0.organization_name", "Acme");

    Ok(())
}

#[laravel::test]
async fn a_feature_is_only_switched_in_its_own_scope(app: Application) -> laravel::Result<()> {
    let admin = admin_named("Ada").await?;
    let acme = organization("Acme").await?;
    let switch = |path: String| {
        app.put(path)
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "active": true }))
    };

    switch("/platform/features/telegram_notifications".into())
        .await
        .assert_not_found();
    switch(format!("/platform/tenants/{}/features/ops_telegram", acme.id))
        .await
        .assert_not_found();
    switch("/platform/features/nonsense".into()).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_see_or_switch_features(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.get("/platform/features")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.put("/platform/features/ops_telegram")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .json(json!({ "active": true }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn deleting_an_organization_clears_its_feature_history(app: Application) -> laravel::Result<()> {
    let admin = admin_named("Ada").await?;
    let acme = organization("Acme").await?;

    app.put(format!("/platform/tenants/{}/features/telegram_notifications", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "active": true }))
        .await
        .assert_redirect();
    app.delete(format!("/platform/tenants/{}", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(FeatureChange::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_organizations_page_switches_its_features(app: Application) -> laravel::Result<()> {
    let admin = admin_named("Ada").await?;
    let acme = organization("Acme").await?;

    let page = || app.get("/platform/tenants").header("Host", PLATFORM).acting_as(&admin);
    page()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tenants.0.features.0.name", "telegram_notifications")
        .equals("tenants.0.features.0.label", "Telegram notifications")
        .equals("tenants.0.features.0.active", false)
        .equals("tenants.0.features.0.last_change", serde_json::Value::Null);

    app.put(format!("/platform/tenants/{}/features/telegram_notifications", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "active": true }))
        .await
        .assert_redirect();

    page()
        .await
        .assert_inertia()
        .equals("tenants.0.features.0.active", true)
        .equals("tenants.0.features.0.last_change.by_name", "Ada");

    Ok(())
}
