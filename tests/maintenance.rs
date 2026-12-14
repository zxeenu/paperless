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
    let stray = format!("tenants/{}/documents/stray.pdf", tenant.id);
    storage::put(&stray, b"%PDF-1.7".to_vec()).await?;
    // Quarantined files have no document, and aren't strays.
    let quarantined = format!("tenants/{}/quarantine/documents/infected", tenant.id);
    storage::put(&quarantined, b"%PDF-1.7".to_vec()).await?;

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
        .assert_error_output_missing(&kept.storage_key)
        .assert_error_output_missing(&quarantined);

    storage::delete(&stray).await?;
    storage::put(&lost.storage_key, b"%PDF-1.7".to_vec()).await?;
    app.command("storage:audit")
        .await
        .assert_successful()
        .assert_error_output_contains("Storage and the documents table agree.");

    Ok(())
}
