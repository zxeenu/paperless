use app::models::{Document, Tenant};
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_storage_audit_finds_files_and_documents_that_dont_match(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let kept = Document::factory().for_tenant(tenant.id).create().await?;
    storage::put(&kept.storage_key, b"%PDF-1.7".to_vec()).await?;
    let lost = Document::factory().for_tenant(tenant.id).create().await?;
    // Still uploading: no file yet is expected.
    Document::factory().for_tenant(tenant.id).incomplete().create().await?;
    let stray = format!("documents/{}/stray.pdf", tenant.id);
    storage::put(&stray, b"%PDF-1.7".to_vec()).await?;

    // A new stray file may still be getting its document, so it isn't reported yet.
    app.command("storage:audit")
        .await
        .assert_failed()
        .assert_error_output_contains(&lost.storage_key)
        .assert_error_output_missing(&stray);

    app.travel(2.hours());
    app.command("storage:audit")
        .await
        .assert_failed()
        .assert_error_output_contains(&format!("No document for {stray}"))
        .assert_error_output_contains(&format!("No file for document {}", lost.id))
        .assert_error_output_missing(&kept.storage_key);

    storage::delete(&stray).await?;
    storage::put(&lost.storage_key, b"%PDF-1.7".to_vec()).await?;
    app.command("storage:audit")
        .await
        .assert_successful()
        .assert_error_output_contains("Storage and the documents table agree.");

    Ok(())
}

#[laravel::test]
async fn files_move_into_their_organizations_folder(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let old = Document::factory()
        .for_tenant(tenant.id)
        .state(|document, _| document.storage_key("documents/signed/abc.pdf".to_string()))
        .create()
        .await?;
    storage::put(&old.storage_key, b"%PDF-1.7".to_vec()).await?;
    let gone = Document::factory()
        .for_tenant(tenant.id)
        .state(|document, _| document.storage_key("documents/gone".to_string()))
        .create()
        .await?;

    app.command("storage:organize --dry-run").await.assert_failed();
    assert_eq!(Document::find_or_fail(old.id).await?.storage_key, old.storage_key);

    app.command("storage:organize")
        .await
        .assert_failed()
        .assert_error_output_contains(&format!("No file for document {}", gone.id));

    let moved = Document::find_or_fail(old.id).await?;
    assert_eq!(moved.storage_key, format!("documents/{}/signed/abc.pdf", tenant.id));
    assert!(storage::exists(&moved.storage_key).await?);
    assert!(!storage::exists("documents/signed/abc.pdf").await?);
    assert_eq!(Document::find_or_fail(gone.id).await?.storage_key, "documents/gone");

    // Running again leaves it where it is.
    app.command("storage:organize").await.assert_failed();
    assert_eq!(Document::find_or_fail(old.id).await?.storage_key, moved.storage_key);

    Ok(())
}
