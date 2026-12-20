// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{Document, Tenant};
use app::uploads::complete_upload;
use laravel::testing::prelude::*;

#[laravel::test]
async fn completing_an_upload_increments_the_version(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).incomplete().create().await?;

    assert!(complete_upload(document.clone(), &document.storage_key, 1024, "abc123".to_string()).await?);

    let completed = Document::find(document.id).await?.expect("document should exist");

    assert!(completed.upload_ended.is_some());
    assert_eq!(completed.size_bytes, Some(1024));
    assert_eq!(completed.sha256.as_deref(), Some("abc123"));
    assert_eq!(completed.version, 2);

    Ok(())
}

#[laravel::test]
async fn an_upload_still_completes_when_the_document_was_renamed_meanwhile(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).incomplete().create().await?;

    // The webhook loaded `document` at version 1, then the user renamed it before the hash finished.
    assert!(document.rename("renamed.pdf".to_string()).await?);

    assert!(complete_upload(document.clone(), &document.storage_key, 1024, "abc123".to_string()).await?);

    let completed = Document::find(document.id).await?.expect("document should exist");

    assert!(completed.upload_ended.is_some());
    assert_eq!(completed.original_filename, "renamed.pdf");
    assert_eq!(completed.version, 3);

    Ok(())
}

#[laravel::test]
async fn a_duplicate_delivery_does_not_complete_the_upload_twice(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).incomplete().create().await?;

    // Both deliveries loaded the document at version 1. The first one wins.
    assert!(complete_upload(document.clone(), &document.storage_key, 1024, "first".to_string()).await?);
    assert!(!complete_upload(document.clone(), &document.storage_key, 2048, "second".to_string()).await?);

    let completed = Document::find(document.id).await?.expect("document should exist");

    assert_eq!(completed.sha256.as_deref(), Some("first"));
    assert_eq!(completed.size_bytes, Some(1024));
    assert_eq!(completed.version, 2);

    Ok(())
}
