use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";

// Not app::testing::configure(): the framework refuses to refresh a production database. These
// routes touch no database.
fn production_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_URL", "https://platform.paperless.test"),
            ("PLATFORM_DOMAIN", PLATFORM),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
            ("BROADCAST_CONNECTION", "discard"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .create()
}

#[laravel::test]
async fn api_docs_are_served_outside_production(app: Application) -> laravel::Result<()> {
    laravel_openapi::remember_routes(&app);

    app.get("/docs/api").header("Host", PLATFORM).await.assert_ok();
    app.get("/docs/api.json").header("Host", PLATFORM).await.assert_ok();

    Ok(())
}

#[laravel::test(app = production_app)]
async fn api_docs_do_not_exist_in_production(app: Application) -> laravel::Result<()> {
    laravel_openapi::remember_routes(&app);
    app.get("/up").header("Host", PLATFORM).await.assert_ok();

    app.get("/docs/api").header("Host", PLATFORM).await.assert_not_found();
    app.get("/docs/api.json")
        .header("Host", PLATFORM)
        .await
        .assert_not_found();

    Ok(())
}
