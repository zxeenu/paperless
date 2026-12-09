use app::features::telegram_notifications;
use app::models::Tenant;
use laravel::feature::HasFeatures as _;
use laravel::testing::prelude::*;

async fn organization(slug: &str) -> laravel::Result<Tenant> {
    let slug = slug.to_string();
    Tenant::factory()
        .state(move |tenant, _| tenant.slug(slug.clone()))
        .create()
        .await
}

#[laravel::test]
async fn a_feature_is_switched_for_one_organization(app: Application) -> laravel::Result<()> {
    let acme = organization("acme").await?;
    let globex = organization("globex").await?;

    app.command("feature:enable telegram_notifications --tenant acme")
        .await
        .assert_successful();

    assert!(acme.features().active(telegram_notifications).await?);
    assert!(!globex.features().active(telegram_notifications).await?);
    app.command("feature:list --tenant acme")
        .await
        .assert_output_contains("telegram_notifications: on");
    app.command("feature:list")
        .await
        .assert_output_contains("telegram_notifications: per organization")
        .assert_output_contains("ops_telegram: off");

    app.command("feature:disable telegram_notifications --tenant acme")
        .await
        .assert_successful();
    // Checked through a command: a flag's value is cached for the rest of a request, and this
    // test's own check above already read it.
    app.command("feature:list --tenant acme")
        .await
        .assert_output_contains("telegram_notifications: off");

    Ok(())
}

#[laravel::test]
async fn the_scope_must_match_the_feature(app: Application) -> laravel::Result<()> {
    organization("acme").await?;

    app.command("feature:enable telegram_notifications")
        .await
        .assert_failed();
    app.command("feature:enable ops_telegram --tenant acme")
        .await
        .assert_failed();
    app.command("feature:enable telegram_notifications --tenant nowhere")
        .await
        .assert_failed();

    Ok(())
}
