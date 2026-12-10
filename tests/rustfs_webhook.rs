use app::{
    config::{domains::Domains, rustfs::RustFs},
    models::{User, document::Document, tenant::Tenant, tenant_user::TenantUser},
};
use laravel::testing::prelude::*;
use laravel::{Application, storage, str};

async fn create_incomplete_document(app: &Application) -> laravel::Result<Document> {
    let _disk = storage::fake("s3").unwrap();

    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let filename = format!("{}.pdf", str::uuid());

    let response = app
        .post("/documents/upload/start")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(serde_json::json!({
            "original_filename": filename,
            "content_type": "application/pdf",
            "size_bytes": 1024,
        }))
        .await;

    response.assert_created();

    let document = Document::query()
        .filter(Document::original_filename.eq(&filename))
        .filter(Document::tenant_id.eq(tenant.id))
        .first()
        .await?
        .expect("Upload should create a document");

    assert!(document.upload_ended.is_none());

    Ok(document)
}

fn webhook_payload(bucket: &str, key: &str, event_name: &str) -> serde_json::Value {
    let encoded_key = urlencoding::encode(key).into_owned();

    serde_json::json!({
        "Records": [
            {
                "eventName": event_name,
                "s3": {
                    "bucket": {
                        "name": bucket,
                    },
                    "object": {
                        "key": encoded_key,
                    },
                },
            },
        ],
    })
}

#[laravel::test]
async fn rustfs_webhook_rejects_missing_authorization(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let domains = config.section::<Domains>();

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .json(serde_json::json!({
            "Records": [],
        }))
        .await
        .assert_status(401);

    Ok(())
}

#[laravel::test]
async fn rustfs_webhook_rejects_invalid_authorization(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let domains = config.section::<Domains>();

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", "Bearer invalid-token")
        .json(serde_json::json!({
            "Records": [],
        }))
        .await
        .assert_status(401);

    Ok(())
}

#[laravel::test]
async fn rustfs_webhook_ignores_wrong_bucket(app: Application) -> laravel::Result<()> {
    let document = create_incomplete_document(&app).await?;

    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    let payload = webhook_payload("some-other-bucket", &document.storage_key, "s3:ObjectCreated:Put");

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(&payload)
        .await
        .assert_ok();

    let unchanged = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should still exist");

    assert!(unchanged.upload_ended.is_none());

    Ok(())
}

#[laravel::test]
async fn rustfs_webhook_ignores_unrelated_event_types(app: Application) -> laravel::Result<()> {
    let document = create_incomplete_document(&app).await?;

    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    let payload = webhook_payload(&rustfs.bucket, &document.storage_key, "s3:ObjectRemoved:Delete");

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(&payload)
        .await
        .assert_ok();

    let unchanged = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should still exist");

    assert!(unchanged.upload_ended.is_none());

    Ok(())
}

#[laravel::test]
async fn rustfs_webhook_ignores_unknown_storage_keys(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    let unknown_key = format!("documents/{}", str::uuid());

    let payload = webhook_payload(&rustfs.bucket, &unknown_key, "s3:ObjectCreated:Put");

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(&payload)
        .await
        .assert_ok();

    Ok(())
}
