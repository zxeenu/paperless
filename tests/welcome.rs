use app::features;
use app::models::{DynamicPlatformConfig, PlatformConfigKey, User, tenant::Tenant};
use app::testing::member_of;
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
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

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
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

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

#[laravel::test]
async fn the_landing_page_lists_the_plans_on_offer_while_billing_is_on(app: Application) -> laravel::Result<()> {
    app.get("/")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .has_count("plans", 0);

    laravel::feature::activate(app::features::billing).await?;
    let page = app.get("/").header("Host", PLATFORM).await;
    let page = page.assert_inertia();
    // Cheapest first; Unlimited is only ever given, so it isn't offered.
    page.equals("plans.0.name", "Free")
        .equals("plans.0.free", true)
        .equals("plans.1.name", "Starter")
        .equals("plans.1.price", "277.78 MVR")
        .equals("plans.1.total", "300.00 MVR")
        .equals("tax.name", "GST")
        .equals("plans.1.interval", "month");
    let names: Vec<String> = app::models::Plan::query()
        .filter(app::models::Plan::unlimited.eq(false))
        .pluck(app::models::Plan::name)
        .await?;
    page.has_count("plans", names.len());

    // Where the platform charges no tax, the price is what people pay.
    app::models::DynamicPlatformConfig::set(
        app::models::PlatformConfigKey::ChargeTax,
        serde_json::json!(false),
        None,
    )
    .await?;
    app.get("/")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("tax", serde_json::Value::Null)
        .equals("plans.1.total", "277.78 MVR");

    Ok(())
}
