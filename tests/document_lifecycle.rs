use app::{
    config::{domains::Domains, rustfs::RustFs},
    models::{User, document::Document, tenant::Tenant, tenant_user::TenantUser},
};
use laravel::{storage, testing::prelude::*, time::ToSpan};

#[laravel::test]
async fn document_upload_lifecycle_is_tenant_isolated_and_idempotent(app: Application) -> laravel::Result<()> {
    let fake_disk = storage::fake("s3").unwrap();

    let config = app.config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    let platform_domain = domains.platform.clone();
    let webhook_token = rustfs.webhook_token.clone();
    let bucket = rustfs.bucket.clone();

    const ORIGINAL_FILENAME: &str = "lifecycle-test.pdf";
    const CONTENT_TYPE: &str = "application/pdf";
    let pdf_content = app::testing::pdf();

    // Set up two tenants and a user belonging to both.
    let user = User::factory().create().await?;

    let tenant_a = Tenant::factory().create().await?;
    let tenant_b = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant_a.id)
        .for_user(user.id)
        .create()
        .await?;

    TenantUser::factory()
        .for_tenant(tenant_b.id)
        .for_user(user.id)
        .create()
        .await?;

    // Start the upload on tenant A.
    let upload_response = app
        .post("/documents/upload/start")
        .header("Host", &tenant_a.domain)
        .acting_as(&user)
        .json(serde_json::json!({
            "original_filename": ORIGINAL_FILENAME,
            "content_type": CONTENT_TYPE,
            "size_bytes": pdf_content.len(),
        }))
        .await;

    upload_response.assert_created();

    // Verify the document was created as incomplete and belongs to tenant A.
    let document = Document::query()
        .filter(Document::original_filename.eq(ORIGINAL_FILENAME))
        .filter(Document::tenant_id.eq(tenant_a.id))
        .first()
        .await?
        .expect("Upload should create a document");

    assert_eq!(document.tenant_id, tenant_a.id);
    assert!(document.upload_ended.is_none());
    assert_eq!(document.content_type, CONTENT_TYPE);
    assert!(document.storage_key.starts_with(&format!("documents/{}/", tenant_a.id)));

    // Verify the upload response matches the persisted document.
    upload_response
        .assert_json_path_where("key", |key: String| key == document.storage_key)
        .assert_json_path_where("method", |method: String| method == "PUT")
        .assert_json_path_where("expires_in", |expires_in: u64| expires_in == 300);

    // Simulate the client uploading the PDF to S3.
    fake_disk.put(&document.storage_key, pdf_content.clone()).await?;

    // Construct an S3 event using a URL-encoded object key.
    let encoded_key = urlencoding::encode(&document.storage_key).into_owned();

    let webhook_payload = serde_json::json!({
        "Records": [
            {
                "eventName": "s3:ObjectCreated:Put",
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
    });

    // Notify the application that the upload completed.
    let webhook_response = app
        .post("/api/webhooks/rustfs")
        .header("Host", &platform_domain)
        .header("Authorization", format!("Bearer {webhook_token}"))
        .json(&webhook_payload)
        .await;

    webhook_response.assert_accepted().assert_json(serde_json::json!({
        "status": "Success",
    }));

    // Verify that the webhook marked the document as complete.
    let completed_document = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should still exist");

    let completed_at = completed_document
        .upload_ended
        .expect("Webhook should mark the document as complete");

    assert_eq!(completed_document.size_bytes, Some(pdf_content.len() as i64));
    assert!(completed_document.sha256.is_some());

    // Replay the same webhook.
    let replay_response = app
        .post("/api/webhooks/rustfs")
        .header("Host", &platform_domain)
        .header("Authorization", format!("Bearer {webhook_token}"))
        .json(&webhook_payload)
        .await;

    replay_response.assert_accepted().assert_json(serde_json::json!({
        "status": "Success",
    }));

    // Verify that duplicate completion did not modify the completion timestamp.
    let replayed_document = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should still exist");

    assert_eq!(replayed_document.upload_ended, Some(completed_at));

    // Generate the expected URL using the configured default disk.
    let expected_url = storage::temporary_url(&document.storage_key, 5.minutes()).await?;

    let expected_path = expected_url
        .split_once("://")
        .and_then(|(_, remainder)| remainder.find('/').map(|index| &remainder[index..]))
        .and_then(|path| path.split('?').next())
        .expect("Temporary URL should contain a storage path")
        .to_string();

    // Tenant A can obtain a download URL.
    let download_response = app
        .get(format!("/documents/{}/download-link", document.id))
        .header("Host", &tenant_a.domain)
        .acting_as(&user)
        .await;

    download_response
        .assert_ok()
        .assert_json_path_where("url", |url: String| {
            url.contains(&expected_path) && url.contains("?expires=") && url.ends_with("&operation=download")
        });

    // Tenant B cannot access tenant A's document.
    app.get(format!("/documents/{}/download-link", document.id))
        .header("Host", &tenant_b.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}
