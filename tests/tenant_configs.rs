use app::models::{ConfigKey, Document, DynamicTenantConfig, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::testing::prelude::*;
use serde_json::json;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn manager_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_of(tenant).await?;
    grant(tenant.id, &user, PermissionName::ManageOrganization).await?;

    Ok(user)
}

#[laravel::test]
async fn managers_set_values_of_each_type(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = manager_of(&tenant).await?;
    let put = |key: &str, value: serde_json::Value| {
        app.put(format!("/organization/configs/{key}"))
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .json(json!({ "value": value }))
    };

    put("login.welcome_message", json!("Hello, Acme"))
        .await
        .assert_redirect();
    put("navigation.show_folders", json!(false)).await.assert_redirect();
    put("documents.per_page", json!(10)).await.assert_redirect();
    // Saving again replaces the value.
    put("documents.per_page", json!(50)).await.assert_redirect();

    assert_eq!(
        DynamicTenantConfig::text(tenant.id, ConfigKey::LoginWelcomeMessage).await?,
        "Hello, Acme"
    );
    assert!(!DynamicTenantConfig::flag(tenant.id, ConfigKey::ShowFolders).await?);
    assert_eq!(DynamicTenantConfig::documents_per_page(tenant.id).await?, 50);

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("configs.0.key", "login.welcome_message")
        .equals("configs.0.type", "string")
        .equals("configs.0.value", "Hello, Acme")
        .equals("configs.0.decided_by", "organization")
        .equals("configs.2.value", 50);

    Ok(())
}

#[laravel::test]
async fn values_must_match_the_keys_type(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = manager_of(&tenant).await?;
    let put = |key: &str, value: serde_json::Value| {
        app.put(format!("/organization/configs/{key}"))
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .json(json!({ "value": value }))
    };

    put("navigation.show_folders", json!("no")).await.assert_unprocessable();
    put("documents.per_page", json!("10")).await.assert_unprocessable();
    put("login.welcome_message", json!({ "text": "hi" }))
        .await
        .assert_unprocessable();
    put("login.welcome_message", json!("x".repeat(1001)))
        .await
        .assert_unprocessable();
    put("no.such.key", json!(true)).await.assert_not_found();

    assert!(DynamicTenantConfig::stored(tenant.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn resetting_goes_back_to_the_default(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = manager_of(&tenant).await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::DocumentsPerPage, json!(5), manager.id).await?;

    app.delete("/organization/configs/documents.per_page")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(DynamicTenantConfig::documents_per_page(tenant.id).await?, 25);
    assert!(DynamicTenantConfig::stored(tenant.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn only_managers_change_settings(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    app.put("/organization/configs/navigation.show_folders")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .json(json!({ "value": false }))
        .await
        .assert_forbidden();
    app.delete("/organization/configs/navigation.show_folders")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    assert!(DynamicTenantConfig::flag(tenant.id, ConfigKey::ShowFolders).await?);

    Ok(())
}

#[laravel::test]
async fn settings_change_the_app(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let by = member.id;
    DynamicTenantConfig::set(tenant.id, ConfigKey::LoginWelcomeMessage, json!("Welcome to Acme"), by).await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::ShowFolders, json!(false), by).await?;
    // Out of range values are kept within 5 to 100.
    DynamicTenantConfig::set(tenant.id, ConfigKey::DocumentsPerPage, json!(1), by).await?;

    for _ in 0..6 {
        Document::factory()
            .for_tenant(tenant.id)
            .uploaded_by(member.id)
            .create()
            .await?;
    }

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("welcome_message", "Welcome to Acme");

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("show_folders", false)
        .equals("per_page", 5_u64)
        .has_count("documents", 5);

    Ok(())
}

#[laravel::test]
async fn the_welcome_message_can_be_emptied(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = manager_of(&tenant).await?;
    let put = |value: &str| {
        app.put("/organization/configs/login.welcome_message")
            .header("Host", &tenant.domain)
            .acting_as(&manager)
            .json(json!({ "value": value }))
    };

    put("Hello, Acme").await.assert_redirect();
    put("").await.assert_redirect().assert_session_missing("errors");

    assert_eq!(
        DynamicTenantConfig::text(tenant.id, ConfigKey::LoginWelcomeMessage).await?,
        ""
    );
    assert_eq!(
        DynamicTenantConfig::resolved(tenant.id, ConfigKey::LoginWelcomeMessage)
            .await?
            .decided_by,
        app::models::ConfigLevel::Organization
    );

    Ok(())
}
