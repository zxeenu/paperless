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

#[laravel::test]
async fn the_console_sets_a_platform_setting_with_the_same_checks(app: Application) -> laravel::Result<()> {
    app.command("settings:set telegram_server_name staging")
        .await
        .assert_successful();
    app.command("settings:set max_pdf_upload_mb 50")
        .await
        .assert_successful();
    app.command("settings:set max_pdf_upload_mb 5000").await.assert_failed();
    app.command("settings:set max_pdf_upload_mb lots").await.assert_failed();
    app.command("settings:set contact_email_address not-an-email")
        .await
        .assert_failed();
    app.command("settings:set nonsense 1")
        .await
        .assert_failed()
        .assert_error_output_contains("telegram_server_name");

    assert_eq!(
        DynamicPlatformConfig::text(PlatformConfigKey::TelegramServerName)
            .await?
            .as_deref(),
        Some("staging")
    );
    assert_eq!(DynamicPlatformConfig::max_pdf_upload_bytes().await?, 50 * 1024 * 1024);
    assert_eq!(DynamicPlatformConfig::contact_email().await?, None);

    Ok(())
}

#[laravel::test]
async fn the_banner_shows_on_every_page_once_platform_admins_set_it(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let member = User::factory().create().await?;
    app::models::TenantUser::factory()
        .for_tenant(acme.id)
        .for_user(member.id)
        .create()
        .await?;
    app::testing::grant(acme.id, &member, app::models::PermissionName::ManageOrganization).await?;
    let banner = "This is a demo environment. Please don't use it for real documents.";

    app.get("/login")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("banner", serde_json::Value::Null);

    app.put("/platform/configs/banner")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": banner }))
        .await
        .assert_redirect();

    // Signed out, signed in to an organization, and on the platform's own pages.
    app.get("/login")
        .header("Host", &acme.domain)
        .await
        .assert_inertia()
        .equals("banner", banner);
    app.get("/documents")
        .header("Host", &acme.domain)
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("banner", banner);
    app.get("/platform/settings")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("banner", banner);

    // Organizations can't set it: it's a platform setting, not one of theirs.
    app.put("/organization/configs/banner")
        .header("Host", &acme.domain)
        .acting_as(&member)
        .json(json!({ "value": "Ours" }))
        .await
        .assert_not_found();

    app.put("/platform/configs/banner")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": "x".repeat(301) }))
        .await
        .assert_invalid(&["value"]);

    Ok(())
}
