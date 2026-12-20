// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::config::{domains::Domains, rustfs::RustFs};
use app::events::signatures::{SignatureProcessed, SignatureUploaded};
use app::events::user_notified::UserNotified;
use app::listeners::signatures::link_uploaded_signature;
use app::models::{Document, DocumentKind, Tenant, TenantUser, User, UserSignatureDocument};
use laravel::testing::prelude::*;
use laravel::{broadcast, storage};
use serde_json::json;

fn png_bytes() -> Vec<u8> {
    app::testing::png(2, 1)
}

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn start_upload(app: &Application, tenant: &Tenant, user: &User) -> laravel::Result<Document> {
    start_upload_of(app, tenant, user, png_bytes().len()).await
}

/// Starts uploading an image of `size_bytes`, the only size storage then keeps.
async fn start_upload_of(
    app: &Application,
    tenant: &Tenant,
    user: &User,
    size_bytes: usize,
) -> laravel::Result<Document> {
    let response = app
        .post("/signatures/upload/start")
        .header("Host", &tenant.domain)
        .acting_as(user)
        .json(json!({ "size_bytes": size_bytes }))
        .await;

    response.assert_created();

    let key = response.json()["key"].as_str().expect("a storage key").to_string();

    Ok(Document::query()
        .filter(Document::storage_key.eq(&key))
        .first()
        .await?
        .expect("the upload should create a pending document"))
}

async fn notify_uploaded(app: &Application, key: &str) {
    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(json!({
            "Records": [{
                "eventName": "s3:ObjectCreated:Put",
                "s3": {
                    "bucket": { "name": rustfs.bucket },
                    "object": { "key": urlencoding::encode(key).into_owned() },
                },
            }],
        }))
        .await
        .assert_accepted();
}

async fn linked_signatures(user: &User) -> laravel::Result<Vec<UserSignatureDocument>> {
    UserSignatureDocument::query()
        .filter(UserSignatureDocument::user_id.eq(user.id) & UserSignatureDocument::deleted_at.is_null())
        .get()
        .await
}

#[laravel::test]
async fn starting_an_upload_creates_a_pending_signature(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let document = start_upload(&app, &tenant, &user).await?;

    assert_eq!(document.kind, DocumentKind::Signature);
    assert_eq!(document.tenant_id, tenant.id);
    assert_eq!(document.created_by_user_id, Some(user.id));
    assert_eq!(document.content_type, "image/png");
    assert!(
        document
            .storage_key
            .starts_with(&format!("tenants/{}/documents/signatures/", tenant.id))
    );
    assert!(document.upload_ended.is_none());
    assert!(linked_signatures(&user).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_uploaded_png_becomes_the_users_signature(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let document = start_upload(&app, &tenant, &user).await?;
    storage::put(&document.storage_key, png_bytes()).await?;

    notify_uploaded(&app, &document.storage_key).await;

    let linked = linked_signatures(&user).await?;
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].document_id, document.id);
    assert_eq!(linked[0].tenant_id, tenant.id);

    broadcasts.assert_broadcasted_where::<SignatureProcessed>(|event| {
        event.payload == json!({ "saved": true, "reason": null })
    });
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| event.payload["type"] == "info");

    Ok(())
}

#[laravel::test]
async fn a_new_signature_replaces_the_old_one(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    for _ in 0..2 {
        let document = start_upload(&app, &tenant, &user).await?;
        storage::put(&document.storage_key, png_bytes()).await?;
        notify_uploaded(&app, &document.storage_key).await;
    }

    let all = UserSignatureDocument::query()
        .filter(UserSignatureDocument::user_id.eq(user.id))
        .get()
        .await?;

    assert_eq!(all.len(), 2);
    assert_eq!(linked_signatures(&user).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_file_that_is_not_a_png_is_thrown_away(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3").unwrap();
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let not_a_picture = "%PDF-1.7 definitely not a picture";
    let document = start_upload_of(&app, &tenant, &user, not_a_picture.len()).await?;
    storage::put(&document.storage_key, not_a_picture).await?;

    notify_uploaded(&app, &document.storage_key).await;

    assert!(linked_signatures(&user).await?.is_empty());
    disk.assert_missing(&document.storage_key).await;

    let discarded = Document::find(document.id).await?.expect("the document row stays");
    assert!(discarded.deleted_at.is_some());

    broadcasts.assert_broadcasted_where::<SignatureProcessed>(|event| {
        event.payload["saved"] == false
            && event.payload["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("1 MB"))
    });
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| event.payload["type"] == "error");

    Ok(())
}

#[laravel::test]
async fn ordinary_documents_are_not_treated_as_signatures(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let document = Document::factory().for_tenant(tenant.id).create().await?;
    storage::put(&document.storage_key, png_bytes()).await?;

    app.listener(
        link_uploaded_signature,
        SignatureUploaded {
            document_id: document.id,
        },
    )
    .await?;

    assert!(linked_signatures(&user).await?.is_empty());
    assert!(
        Document::find(document.id)
            .await?
            .expect("still there")
            .deleted_at
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn a_repeated_delivery_links_the_signature_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let document = start_upload(&app, &tenant, &user).await?;
    storage::put(&document.storage_key, png_bytes()).await?;
    notify_uploaded(&app, &document.storage_key).await;

    app.listener(
        link_uploaded_signature,
        SignatureUploaded {
            document_id: document.id,
        },
    )
    .await?;

    let all = UserSignatureDocument::query()
        .filter(UserSignatureDocument::user_id.eq(user.id))
        .get()
        .await?;
    assert_eq!(all.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_signature_cannot_be_uploaded_while_impersonating(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let tenant = Tenant::factory().create().await?;
    let impersonator = member_of(&tenant).await?;
    let user = member_of(&tenant).await?;

    app.post("/signatures/upload/start")
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&user)
        .with_session(json!({ "impersonator_id": impersonator.id, "impersonated_tenant_id": tenant.id }))
        .json(json!({ "size_bytes": png_bytes().len() }))
        .await
        .assert_forbidden();

    let pending = Document::query()
        .filter(Document::kind.eq(DocumentKind::Signature))
        .count()
        .await?;
    assert_eq!(pending, 0);

    Ok(())
}

#[laravel::test]
async fn starting_signature_uploads_is_throttled(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let start = || {
        app.post("/signatures/upload/start")
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(&user)
            .json(json!({ "size_bytes": png_bytes().len() }))
    };

    for _ in 0..5 {
        start().await.assert_created();
    }
    start().await.assert_status(429);

    Ok(())
}

#[laravel::test]
async fn a_signature_larger_than_the_resolution_limit_is_thrown_away(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3").unwrap();
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let too_wide = app::testing::png(4001, 10);
    let document = start_upload_of(&app, &tenant, &user, too_wide.len()).await?;
    storage::put(&document.storage_key, too_wide).await?;

    notify_uploaded(&app, &document.storage_key).await;

    assert!(linked_signatures(&user).await?.is_empty());
    disk.assert_missing(&document.storage_key).await;
    broadcasts.assert_broadcasted_where::<SignatureProcessed>(|event| {
        event.payload["saved"] == false
            && event.payload["reason"].as_str().is_some_and(|reason| {
                reason.contains("4001 × 10 pixels") && reason.contains("4000 pixels wide or tall")
            })
    });

    Ok(())
}

#[laravel::test]
async fn only_signatures_of_a_megabyte_or_less_are_started(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    for size_bytes in [0, 1024 * 1024 + 1] {
        app.post("/signatures/upload/start")
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(&user)
            .json(json!({ "size_bytes": size_bytes }))
            .await
            .assert_invalid(&["size_bytes"]);
    }
    assert_eq!(
        Document::query()
            .filter(Document::kind.eq(DocumentKind::Signature))
            .count()
            .await?,
        0
    );

    Ok(())
}
