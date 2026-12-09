use app::features;
use app::models::{DynamicPlatformConfig, PlatformConfigKey, User, tenant::Tenant, tenant_user::TenantUser};
use laravel::feature;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

#[laravel::test]
async fn guests_see_the_landing_page(app: Application) -> laravel::Result<()> {
    // With nothing chosen, there's no contact email and the demo is this app's sign-in page.
    let sign_in = format!("{}/login", laravel::config().app.url.trim_end_matches('/'));
    app.get("/")
        .header("Host", PLATFORM)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Landing")
        .equals("contact_email", serde_json::Value::Null)
        .equals("demo_url", sign_in);

    let admin = User::factory().create().await?;
    DynamicPlatformConfig::set(
        PlatformConfigKey::ContactEmailAddress,
        json!("hello@paperless.example"),
        admin.id,
    )
    .await?;
    DynamicPlatformConfig::set(
        PlatformConfigKey::DemoUrl,
        json!("https://demo.paperless.example/login"),
        admin.id,
    )
    .await?;

    app.get("/")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("contact_email", "hello@paperless.example")
        .equals("demo_url", "https://demo.paperless.example/login");

    Ok(())
}

#[laravel::test]
async fn organization_domains_send_guests_to_sign_in(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/")
        .header("Host", &tenant.domain)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn signed_in_members_go_from_the_landing_page_to_their_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    app.get("/")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn the_login_page_is_accessible_to_guests(app: Application) {
    app.get("/login").await.assert_ok();
}

#[laravel::test]
async fn the_login_page_leads_home_to_the_platform_landing_page(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .component("Login")
        .equals("home_url", format!("http://{PLATFORM}/"));

    Ok(())
}

#[laravel::test]
async fn authenticated_tenant_members_can_access_the_documents_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_sign_in_form_is_filled_in_only_while_prefill_is_on_and_set(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    DynamicPlatformConfig::set(
        PlatformConfigKey::SignInPrefillEmail,
        json!("demo@paperless.example"),
        admin.id,
    )
    .await?;

    let login = || app.get("/login").header("Host", PLATFORM);
    login()
        .await
        .assert_inertia()
        .equals("prefill_email", serde_json::Value::Null)
        .equals("prefill_password", serde_json::Value::Null);

    feature::fake(features::sign_in_prefill, true);
    login()
        .await
        .assert_inertia()
        .equals("prefill_email", serde_json::Value::Null);

    DynamicPlatformConfig::set(PlatformConfigKey::SignInPrefillPassword, json!("try-it-out"), admin.id).await?;
    login()
        .await
        .assert_inertia()
        .equals("prefill_email", "demo@paperless.example")
        .equals("prefill_password", "try-it-out");

    let tenant = Tenant::factory().create().await?;
    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .equals("prefill_email", serde_json::Value::Null)
        .equals("prefill_password", serde_json::Value::Null);

    Ok(())
}
