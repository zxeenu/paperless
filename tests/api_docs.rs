use laravel::testing::prelude::*;
use std::path::PathBuf;

const PLATFORM: &str = "platform.paperless.test";

fn production_database() -> PathBuf {
    std::env::temp_dir().join(format!("paperless-api-docs-{}.sqlite", std::process::id()))
}

// Not app::testing::configure(): the framework refuses to refresh a database outside `testing`.
// The 404 page still reads the database for its shared props, so the test migrates a database of
// its own.
fn production_app() -> Application {
    let database = format!("sqlite://{}?mode=rwc", production_database().display());

    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", database.as_str()),
            ("APP_URL", "https://platform.paperless.test"),
            ("PLATFORM_DOMAIN", PLATFORM),
            ("TRUSTED_EXTERNAL_DOMAINS", "paperless.test"),
            // Long enough for production, which refuses to start with a short one.
            ("RUSTFS_WEBHOOK_TOKEN", "paperless-test-webhook-token-for-production"),
            ("AWS_BUCKET", "paperless-test"),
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
