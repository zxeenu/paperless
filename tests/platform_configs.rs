use app::models::{DynamicPlatformConfig, PlatformConfigKey, Tenant, User};
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

#[laravel::test]
async fn platform_admins_set_and_reset_the_contact_email(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.put("/platform/configs/contact_email_address")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": "help@paperless.test" }))
        .await
        .assert_redirect();

    assert_eq!(
        DynamicPlatformConfig::contact_email().await?.as_deref(),
        Some("help@paperless.test")
    );

    app.get("/platform/settings")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Settings/Index")
        .equals("configs.0.key", "contact_email_address")
        .equals("configs.0.value", "help@paperless.test")
        .equals("configs.0.is_set", true);

    app.delete("/platform/configs/contact_email_address")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(DynamicPlatformConfig::contact_email().await?, None);
    assert!(DynamicPlatformConfig::stored().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_contact_email_must_be_an_email_address(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let put = |value: serde_json::Value| {
        app.put("/platform/configs/contact_email_address")
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "value": value }))
    };

    put(json!("not an email")).await.assert_unprocessable();
    put(json!(true)).await.assert_unprocessable();
    put(json!("x")).await.assert_unprocessable();
    app.put("/platform/configs/no.such.key")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": "x" }))
        .await
        .assert_not_found();

    assert!(DynamicPlatformConfig::stored().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn platform_settings_are_for_platform_admins_only(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.get("/platform/settings")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.put("/platform/configs/contact_email_address")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .json(json!({ "value": "evil@example.com" }))
        .await
        .assert_forbidden();
    app.delete("/platform/configs/contact_email_address")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .await
        .assert_forbidden();

    assert_eq!(DynamicPlatformConfig::contact_email().await?, None);

    Ok(())
}

#[laravel::test]
async fn the_login_page_shows_the_contact_email(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory().admin().create().await?;

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("contact_email", serde_json::Value::Null);

    DynamicPlatformConfig::set(
        PlatformConfigKey::ContactEmailAddress,
        json!("help@paperless.test"),
        admin.id,
    )
    .await?;

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("contact_email", "help@paperless.test");

    Ok(())
}
