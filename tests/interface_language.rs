use app::models::Tenant;
use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";
const ENGLISH_ONLY: &str = r#"<meta name="english-only" content="platform">"#;

#[laravel::test]
async fn the_platforms_pages_are_marked_english_only_and_an_organizations_are_not(
    app: Application,
) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;

    app.get("/login")
        .header("Host", PLATFORM)
        .await
        .assert_ok()
        .assert_see_html(ENGLISH_ONLY);
    app.get("/login")
        .header("Host", &acme.domain)
        .await
        .assert_ok()
        .assert_dont_see_html(ENGLISH_ONLY);

    Ok(())
}
