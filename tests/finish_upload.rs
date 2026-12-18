// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::events::document_uploaded::DocumentUploaded;
use app::jobs::FinishUpload;
use app::models::{Document, Tenant, TenantUser, User};
use app::testing::pdf;
use laravel::testing::prelude::*;
use laravel::{broadcast, storage};

async fn pending_upload() -> laravel::Result<Document> {
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .incomplete()
        .create()
        .await
}

#[laravel::test]
async fn an_arrived_file_completes_its_upload(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let document = pending_upload().await?;
    storage::put(&document.storage_key, pdf()).await?;

    app.job(FinishUpload {
        key: document.storage_key.clone(),
    })
    .await
    .assert_succeeded();

    assert!(Document::find_or_fail(document.id).await?.upload_ended.is_some());
    broadcasts.assert_broadcasted_times::<DocumentUploaded>(1);

    // Storage sending the same event again changes nothing.
    app.job(FinishUpload {
        key: document.storage_key,
    })
    .await
    .assert_succeeded();
    broadcasts.assert_broadcasted_times::<DocumentUploaded>(1);

    Ok(())
}

#[laravel::test]
async fn a_file_storage_cant_read_fails_the_attempt_for_a_retry(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let document = pending_upload().await?;

    // Storage said it arrived, but reading it fails.
    app.job(FinishUpload {
        key: document.storage_key.clone(),
    })
    .await
    .assert_failed();

    let document = Document::find_or_fail(document.id).await?;
    assert!(document.upload_ended.is_none());
    assert!(document.deleted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_file_with_no_document_is_ignored(app: Application) -> laravel::Result<()> {
    app.job(FinishUpload {
        key: "tenants/nobody/documents/unknown.pdf".to_string(),
    })
    .await
    .assert_succeeded();

    Ok(())
}

#[laravel::test]
async fn a_document_stored_in_another_organizations_folder_is_never_read(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let document = pending_upload().await?;
    let elsewhere = Tenant::factory().create().await?;
    let key = Document::storage_key_for(elsewhere.id, "stray.pdf")?;
    document.versioned_update().storage_key(key.clone()).await?;
    storage::put(&key, pdf()).await?;

    app.job(FinishUpload { key }).await.assert_failed();
    assert!(Document::find_or_fail(document.id).await?.upload_ended.is_none());

    Ok(())
}
