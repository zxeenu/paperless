// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::config::{domains::Domains, rustfs::RustFs};
use app::events::document_uploaded::{DocumentRefused, DocumentUploaded};
use app::events::user_notified::UserNotified;
use app::models::{Document, DynamicPlatformConfig, PlatformConfigKey, Tenant, TenantUser, User};
use app::testing::pdf;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::{broadcast, storage};
use serde_json::{Value, json};

const MB: i64 = 1024 * 1024;

/// [`pdf`], encrypted. With an empty `user_password` anyone can open it; only its permissions
/// are restricted.
fn encrypted(user_password: &str) -> Vec<u8> {
    use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};

    let mut document = lopdf::Document::load_mem(&pdf()).unwrap();
    document.trailer.set(
        "ID",
        vec![
            lopdf::Object::string_literal(b"0123456789abcdef".to_vec()),
            lopdf::Object::string_literal(b"0123456789abcdef".to_vec()),
        ],
    );
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &document,
        owner_password: "owner",
        user_password,
        key_length: 128,
        permissions: Permissions::PRINTABLE,
    })
    .unwrap();
    document.encrypt(&state).unwrap();

    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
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

async fn start_upload(app: &Application, tenant: &Tenant, user: &User, body: Value) -> TestResponse {
    app.post("/documents/upload/start")
        .header("Host", &tenant.domain)
        .acting_as(user)
        .json(body)
        .await
}

/// Starts uploading `filename` as a PDF of `size_bytes`, and returns its pending document.
async fn pending_document(
    app: &Application,
    tenant: &Tenant,
    user: &User,
    filename: &str,
    size_bytes: usize,
) -> laravel::Result<Document> {
    let response = start_upload(
        app,
        tenant,
        user,
        json!({ "original_filename": filename, "content_type": "application/pdf", "size_bytes": size_bytes }),
    )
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

#[laravel::test]
async fn uploads_must_be_pdfs_within_the_platforms_limit(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let upload = |filename: &str, content_type: &str, size_bytes: i64| {
        start_upload(
            &app,
            &tenant,
            &user,
            json!({ "original_filename": filename, "content_type": content_type, "size_bytes": size_bytes }),
        )
    };

    upload("photo.png", "image/png", MB)
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("original_filename", "Only PDF files can be uploaded.")]);
    upload("photo.png", "application/pdf", MB)
        .await
        .assert_status(422)
        .assert_invalid(&["original_filename"]);
    upload("empty.pdf", "application/pdf", 0)
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("size_bytes", "The file is empty.")]);

    // 25 MB unless platform admins choose otherwise.
    upload("big.PDF", "application/pdf", 25 * MB).await.assert_created();
    upload("bigger.pdf", "application/pdf", 25 * MB + 1)
        .await
        .assert_status(422)
        .assert_invalid(&["size_bytes"]);

    DynamicPlatformConfig::set(PlatformConfigKey::MaxPdfUploadMb, json!(2), user.id).await?;
    upload("small.pdf", "application/pdf", 2 * MB).await.assert_created();
    upload("big.pdf", "application/pdf", 2 * MB + 1)
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("size_bytes", "PDFs can be at most 2 MB.")]);

    Ok(())
}

#[laravel::test]
async fn a_real_pdf_completes_its_upload(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let bytes = pdf();

    let document = pending_document(&app, &tenant, &user, "contract.pdf", bytes.len()).await?;
    storage::put(&document.storage_key, bytes).await?;
    notify_uploaded(&app, &document.storage_key).await;

    // Restricted, but it opens without a password.
    let restricted_bytes = encrypted("");
    let restricted = pending_document(&app, &tenant, &user, "restricted.pdf", restricted_bytes.len()).await?;
    storage::put(&restricted.storage_key, restricted_bytes).await?;
    notify_uploaded(&app, &restricted.storage_key).await;
    assert!(Document::find_or_fail(restricted.id).await?.upload_ended.is_some());

    let completed = Document::find_or_fail(document.id).await?;
    assert!(completed.upload_ended.is_some());
    assert!(completed.deleted_at.is_none());
    broadcasts.assert_broadcasted::<DocumentUploaded>();
    broadcasts.assert_not_broadcasted::<DocumentRefused>();

    Ok(())
}

#[laravel::test]
async fn files_that_arent_usable_pdfs_are_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    let mut truncated = pdf();
    truncated.truncate(truncated.len() / 3);

    for (bytes, reason) in [
        (b"<html>not a pdf</html>".to_vec(), "isn't a PDF"),
        (truncated, "is damaged and can't be opened"),
        (encrypted("open sesame"), "is password-protected"),
    ] {
        let document = pending_document(&app, &tenant, &user, "contract.pdf", bytes.len()).await?;
        storage::put(&document.storage_key, bytes).await?;

        notify_uploaded(&app, &document.storage_key).await;

        let refused = Document::find_or_fail(document.id).await?;
        assert!(refused.deleted_at.is_some(), "a file that {reason} was kept");
        assert!(refused.upload_ended.is_none());
        disk.assert_missing(&document.storage_key).await;
        broadcasts.assert_broadcasted::<DocumentRefused>();
        broadcasts.assert_not_broadcasted::<DocumentUploaded>();
        let expected = format!("contract.pdf {reason}, so it wasn't uploaded.");
        broadcasts.assert_broadcasted_where::<UserNotified>(|event| event.payload["message"] == expected);
    }

    Ok(())
}

#[laravel::test]
async fn a_file_of_another_size_than_signed_is_refused_and_ops_hear(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    // Storage should have refused it: the upload link was signed for 1024 bytes.
    let document = pending_document(&app, &tenant, &user, "contract.pdf", 1024).await?;
    let mut bigger = pdf();
    bigger.resize(MB as usize, b' ');
    storage::put(&document.storage_key, bigger).await?;

    notify_uploaded(&app, &document.storage_key).await;

    assert!(Document::find_or_fail(document.id).await?.deleted_at.is_some());
    disk.assert_missing(&document.storage_key).await;
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| {
        event.payload["message"] == "contract.pdf isn't the size its upload was signed for, so it wasn't uploaded."
    });
    assert!(app::ops::alert_cache()?.has("ops:alert:upload-size-mismatch").await?);

    Ok(())
}

#[laravel::test]
async fn files_over_a_limit_lowered_since_they_started_are_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    DynamicPlatformConfig::set(PlatformConfigKey::MaxPdfUploadMb, json!(2), user.id).await?;

    let mut large = pdf();
    large.resize(MB as usize + 1, b' ');
    let document = pending_document(&app, &tenant, &user, "contract.pdf", large.len()).await?;
    DynamicPlatformConfig::set(PlatformConfigKey::MaxPdfUploadMb, json!(1), user.id).await?;
    storage::put(&document.storage_key, large).await?;

    notify_uploaded(&app, &document.storage_key).await;

    assert!(Document::find_or_fail(document.id).await?.deleted_at.is_some());
    disk.assert_missing(&document.storage_key).await;
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| {
        event.payload["message"] == "contract.pdf is larger than 1 MB, so it wasn't uploaded."
    });

    Ok(())
}

#[laravel::test]
async fn starting_uploads_is_throttled_per_user(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let other = member_of(&tenant).await?;
    let body = || json!({ "original_filename": "contract.pdf", "content_type": "application/pdf", "size_bytes": MB });

    for _ in 0..20 {
        start_upload(&app, &tenant, &user, body()).await.assert_created();
    }
    start_upload(&app, &tenant, &user, body()).await.assert_status(429);

    // The limit is each user's own.
    start_upload(&app, &tenant, &other, body()).await.assert_created();

    Ok(())
}

#[laravel::test]
async fn uploaded_names_are_cleaned_and_never_used_for_the_storage_key(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    // Shown as "invoicefdp.exe" in a right-to-left aware viewer, but a PDF.
    let response = start_upload(
        &app,
        &tenant,
        &user,
        json!({ "original_filename": "../invoice\u{202E}fdp.exe .PDF", "content_type": "application/pdf", "size_bytes": MB }),
    )
    .await;
    response.assert_created();

    let key = response.json()["key"].as_str().expect("a key").to_string();
    let document = Document::query()
        .filter(Document::storage_key.eq(&key))
        .first()
        .await?
        .expect("the upload's document");
    assert_eq!(document.original_filename, "-invoicefdp.exe.pdf");
    assert!(!key.contains("invoice"));

    // Something invisible after the extension doesn't hide a PDF, and doesn't make one either.
    start_upload(
        &app,
        &tenant,
        &user,
        json!({ "original_filename": "scan.pdf\u{200B}", "content_type": "application/pdf", "size_bytes": MB }),
    )
    .await
    .assert_created();
    start_upload(
        &app,
        &tenant,
        &user,
        json!({ "original_filename": "scan.pdf.exe", "content_type": "application/pdf", "size_bytes": MB }),
    )
    .await
    .assert_status(422)
    .assert_invalid(&["original_filename"]);

    Ok(())
}
