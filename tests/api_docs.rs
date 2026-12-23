use app::testing::{PRODUCTION_PLATFORM as PLATFORM, production, production_database};
use laravel::testing::prelude::*;

// The 404 page still reads the database for its shared props, so the production test migrates a
// database of its own.

#[laravel::test]
async fn api_docs_are_served_outside_production(app: Application) -> laravel::Result<()> {
    laravel_openapi::remember_routes(&app);

    app.get("/docs/api").header("Host", PLATFORM).await.assert_ok();
    app.get("/docs/api.json").header("Host", PLATFORM).await.assert_ok();

    Ok(())
}

#[laravel::test(app = production)]
async fn api_docs_do_not_exist_in_production(app: Application) -> laravel::Result<()> {
    app.command("migrate --force").await.assert_successful();
    laravel_openapi::remember_routes(&app);
    app.get("/up").header("Host", PLATFORM).await.assert_ok();

    app.get("/docs/api").header("Host", PLATFORM).await.assert_not_found();
    app.get("/docs/api.json")
        .header("Host", PLATFORM)
        .await
        .assert_not_found();

    std::fs::remove_file(production_database())?;

    Ok(())
}
