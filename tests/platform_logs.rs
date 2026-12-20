use app::models::User;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PLATFORM: &str = "platform.paperless.test";

const WARNING: &str = r#"{"time":"2026-12-20T08:00:00Z","level":"warn","message":"A slow query","target":"sqlx::query","job":{"name":"signing.sign"}}"#;
const ERROR: &str = r#"{"time":"2026-12-20T09:00:00Z","level":"error","message":"A test error","target":"laravel::errors","request":{"id":"req-1","method":"GET","path":"/platform/test-error"},"error":{"type":"laravel::Error","location":"src/x.rs:1:1","causes":["A test error"]}}"#;

#[laravel::test]
async fn platform_admins_read_the_drained_logs_newest_first(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    storage::put("logs/app/laravel.2026-12-20.log", format!("{WARNING}\n{ERROR}\n")).await?;
    storage::put("logs/queue/laravel.2026-12-19.log", format!("{WARNING}\nnot json\n")).await?;
    storage::put("tenants/x/documents/secret.pdf", "%PDF").await?;
    let admin = User::factory().admin().create().await?;
    let logs = |query: &str| {
        app.get(format!("/platform/logs{query}"))
            .header("Host", PLATFORM)
            .acting_as(&admin)
    };

    logs("")
        .await
        .assert_inertia()
        .component("Platform/Logs/Index")
        .has_count("files", 2)
        .equals("files.0.service", "app")
        .equals("files.0.date", "2026-12-20")
        .equals("file", "logs/app/laravel.2026-12-20.log")
        .equals("matched", 2)
        .equals("entries.0.level", "error")
        .equals("entries.0.request_path", "/platform/test-error")
        .equals("entries.0.error_causes", json!(["A test error"]))
        .equals("entries.1.context", "job signing.sign");

    logs("?level=warn")
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.message", "A slow query");
    logs("?search=TEST-ERROR")
        .await
        .assert_inertia()
        .has_count("entries", 1);

    // Lines in another format are kept whole.
    logs("?file=logs/queue/laravel.2026-12-19.log")
        .await
        .assert_inertia()
        .equals("entries.0.message", "not json")
        .equals("entries.0.level", Value::Null);

    // Only a listed log file is read.
    logs("?file=tenants/x/documents/secret.pdf")
        .await
        .assert_inertia()
        .equals("file", Value::Null)
        .has_count("entries", 0);

    Ok(())
}

#[laravel::test]
async fn an_alerts_link_finds_its_request_in_whichever_service_logged_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    storage::put("logs/app/laravel.2026-12-20.log", format!("{WARNING}\n")).await?;
    storage::put("logs/queue/laravel.2026-12-20.log", format!("{ERROR}\n")).await?;
    storage::put("logs/app/laravel.2026-12-19.log", format!("{ERROR}\n")).await?;
    let admin = User::factory().admin().create().await?;

    app.get("/platform/logs?search=req-1")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("file", "logs/queue/laravel.2026-12-20.log")
        .equals("entries.0.request_id", "req-1");

    Ok(())
}

#[laravel::test]
async fn copying_now_drains_this_process_logs(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let admin = User::factory().admin().create().await?;

    app.post("/platform/log-drains")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_see_the_logs(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/platform/logs")
        .header("Host", PLATFORM)
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post("/platform/log-drains")
        .header("Host", PLATFORM)
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}
