// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::jobs::FinishUpload;
use app::{
    config::{domains::Domains, rustfs::RustFs},
    models::{User, document::Document, tenant::Tenant, tenant_user::TenantUser},
};
use laravel::testing::prelude::*;
use laravel::{Application, queue, storage, str};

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
        .assert_accepted();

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
        .assert_accepted();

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

    let unknown_key = format!("tenants/{}/documents/{}", str::uuid(), str::uuid());

    let payload = webhook_payload(&rustfs.bucket, &unknown_key, "s3:ObjectCreated:Put");

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(&payload)
        .await
        .assert_accepted();

    Ok(())
}

#[laravel::test]
async fn rustfs_webhook_queues_each_arrived_upload_to_be_finished(app: Application) -> laravel::Result<()> {
    let document = create_incomplete_document(&app).await?;
    let queue = queue::fake();

    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    let record =
        |bucket: &str, key: &str, event_name: &str| webhook_payload(bucket, key, event_name)["Records"][0].clone();
    let payload = serde_json::json!({
        "Records": [
            record(&rustfs.bucket, &document.storage_key, "s3:ObjectCreated:Put"),
            record(&rustfs.bucket, &document.storage_key, "s3:ObjectRemoved:Delete"),
            record("some-other-bucket", &document.storage_key, "s3:ObjectCreated:Put"),
            record(&rustfs.bucket, "spool/elsewhere.json", "s3:ObjectCreated:Put"),
            // Moving a file into quarantine, and keys in the old layout, never finish an upload.
            record(&rustfs.bucket, &document.quarantine_key(), "s3:ObjectCreated:Copy"),
            record(&rustfs.bucket, &format!("documents/{}/x", document.tenant_id), "s3:ObjectCreated:Put"),
        ],
    });

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(&payload)
        .await
        .assert_accepted();

    queue.assert_pushed_times::<FinishUpload>(1);
    queue.assert_pushed_where::<FinishUpload>(|job| job.key == document.storage_key);

    // Finishing it is the job's work, not the webhook's.
    assert!(Document::find_or_fail(document.id).await?.upload_ended.is_none());

    Ok(())
}

#[laravel::test]
async fn webhook_keys_are_decoded_once_and_matched_exactly(app: Application) -> laravel::Result<()> {
    let document = create_incomplete_document(&app).await?;
    let queue = queue::fake();

    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    let created = |key: String| {
        serde_json::json!({
            "eventName": "s3:ObjectCreated:Put",
            "s3": { "bucket": { "name": rustfs.bucket }, "object": { "key": key } },
        })
    };
    // Every character percent-encoded, as storage may send it, decodes to the key itself; a key
    // encoded twice decodes once, to something else.
    let every_character: String = document
        .storage_key
        .bytes()
        .map(|byte| format!("%{byte:02X}"))
        .collect();
    let twice = document.storage_key.replace('-', "%252D");

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(serde_json::json!({ "Records": [created(every_character), created(twice.clone())] }))
        .await
        .assert_accepted();

    // Decoded twice, the second key would be the document's too. Decoded once, its organization
    // id holds `%2D` and isn't a document key, so nothing is queued for it.
    queue.assert_pushed_times::<FinishUpload>(1);
    queue.assert_pushed_where::<FinishUpload>(|job| job.key == document.storage_key);

    Ok(())
}

#[laravel::test]
async fn keys_that_only_look_alike_finish_nothing(app: Application) -> laravel::Result<()> {
    let document = create_incomplete_document(&app).await?;
    let (folder, name) = document.storage_key.rsplit_once('/').expect("the key has a folder");

    for look_alike in [
        format!("{}/", document.storage_key),
        document.storage_key.to_uppercase(),
        format!("{folder}/./{name}"),
        format!("{folder}//{name}"),
        format!(" {}", document.storage_key),
        document.storage_key.replace('-', "%2D"),
    ] {
        storage::put(&look_alike, app::testing::pdf()).await?;
        app.job(FinishUpload { key: look_alike }).await.assert_succeeded();
    }

    assert!(Document::find_or_fail(document.id).await?.upload_ended.is_none());

    Ok(())
}

#[test]
fn storage_keys_are_built_only_from_plain_names() {
    let tenant = str::uuid();

    assert_eq!(
        Document::storage_key_for(tenant, "signed/0b7c.pdf").unwrap(),
        format!("tenants/{tenant}/documents/signed/0b7c.pdf")
    );
    for unsafe_name in [
        "my contract.pdf",
        "../other-tenant/file.pdf",
        "signed/../x.pdf",
        "./x.pdf",
        "a//b.pdf",
        "/x.pdf",
        "x/",
        "",
        "Contract.pdf",
        "café.pdf",
        "x%2F.pdf",
        "x+y.pdf",
    ] {
        assert!(
            Document::storage_key_for(tenant, unsafe_name).is_err(),
            "{unsafe_name:?} should be refused"
        );
    }
}

#[test]
fn only_keys_in_an_organizations_documents_folder_are_document_keys() {
    let tenant = str::uuid();

    for key in [
        format!("tenants/{tenant}/documents/0b7c"),
        format!("tenants/{tenant}/documents/signed/0b7c.pdf"),
    ] {
        assert!(Document::is_document_key(&key), "{key} is a document key");
    }
    for key in [
        format!("tenants/{tenant}/quarantine/documents/0b7c"),
        format!("tenants/{tenant}/documents/"),
        format!("tenants/{tenant}/documentsx/0b7c"),
        format!("documents/{tenant}/0b7c"),
        format!("tenants/{}/documents/0b7c", tenant.simple()),
        "tenants/not-a-uuid/documents/0b7c".to_string(),
        "tenants/".to_string(),
    ] {
        assert!(!Document::is_document_key(&key), "{key} isn't a document key");
    }
}

#[laravel::test]
async fn quarantine_keeps_a_file_under_its_organization_outside_documents(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let name = document.storage_key.rsplit('/').next().unwrap();

    assert_eq!(
        document.quarantine_key(),
        format!("tenants/{}/quarantine/documents/{name}", tenant.id)
    );
    assert!(!Document::is_document_key(&document.quarantine_key()));

    Ok(())
}
