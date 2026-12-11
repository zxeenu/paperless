use app::models::{Document, DocumentDownload, PermissionName, Tenant, TenantUser, User};
use app::testing::{grant, pdf};
use laravel::storage;
use laravel::testing::prelude::*;

const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) Firefox/133.0";

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    Ok(user)
}

async fn stored_document(tenant: &Tenant, uploader: &User) -> laravel::Result<Document> {
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(uploader.id)
        .create()
        .await?;
    storage::put(&document.storage_key, pdf()).await?;
    Ok(document)
}

async fn log_of(document: &Document) -> laravel::Result<Vec<DocumentDownload>> {
    DocumentDownload::query()
        .filter(DocumentDownload::original_document_id.eq(document.id))
        .order_by(DocumentDownload::created_at.asc())
        .get()
        .await
}

#[laravel::test]
async fn opening_and_downloading_are_logged_with_where_they_came_from(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let uploader = member_of(&tenant).await?;
    let document = stored_document(&tenant, &uploader).await?;
    let get = |query: &str| {
        app.get(format!("/documents/{}/file{query}", document.id))
            .header("Host", &tenant.domain)
            .header("User-Agent", BROWSER)
            .acting_as(&uploader)
    };

    get("")
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "inline");
    get("?download=true")
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "attachment")
        .assert_header_contains("content-disposition", &document.original_filename)
        .assert_header("content-type", "application/pdf")
        .assert_header("x-content-type-options", "nosniff");

    // A viewer reading the rest of the file in ranges isn't a new download.
    get("").header("Range", "bytes=100-199").await.assert_status(206);

    let log = log_of(&document).await?;
    let actions: Vec<_> = log.iter().map(|entry| entry.action.as_str()).collect();
    assert_eq!(actions, ["opened", "downloaded"]);
    let entry = &log[1];
    assert_eq!(entry.user_id, Some(uploader.id));
    assert_eq!(entry.user_name.as_deref(), Some(uploader.name.as_str()));
    assert_eq!(entry.filename, document.original_filename);
    assert!(entry.ip_address.is_some());
    assert_eq!(entry.user_agent.as_deref(), Some(BROWSER));
    assert!(!entry.is_signed_copy());

    Ok(())
}

#[laravel::test]
async fn refused_downloads_are_not_logged(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let uploader = member_of(&tenant).await?;
    let bystander = member_of(&tenant).await?;
    let document = stored_document(&tenant, &uploader).await?;

    app.get(format!("/documents/{}/file?download=true", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&bystander)
        .await
        .assert_forbidden();

    assert!(log_of(&document).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_uploader_and_those_who_see_every_document_see_the_log(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let uploader = member_of(&tenant).await?;
    let downloader = member_of(&tenant).await?;
    grant(tenant.id, &downloader, PermissionName::DownloadAnyDocument).await?;
    let document = stored_document(&tenant, &uploader).await?;

    app.get(format!("/documents/{}/file?download=true", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&downloader)
        .await
        .assert_ok();

    let properties = |user: &User| {
        app.get(format!("/documents/{}/properties", document.id))
            .header("Host", &tenant.domain)
            .acting_as(user)
    };
    properties(&uploader)
        .await
        .assert_ok()
        .assert_json_path_where("downloads", |downloads: serde_json::Value| {
            downloads.as_array().is_some_and(|entries| {
                entries.len() == 1
                    && entries[0]["user_name"] == downloader.name.as_str()
                    && entries[0]["action"] == "downloaded"
            })
        });

    // Allowed to download any document, but not to see who else did.
    properties(&downloader)
        .await
        .assert_ok()
        .assert_json_path_where("downloads", |downloads: serde_json::Value| downloads.is_null());

    grant(tenant.id, &downloader, PermissionName::ViewAnyDocument).await?;
    properties(&downloader)
        .await
        .assert_ok()
        .assert_json_path_where("downloads", |downloads: serde_json::Value| downloads.is_array());

    Ok(())
}

#[laravel::test]
async fn large_files_redirect_to_a_short_storage_link_and_are_still_logged(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let uploader = member_of(&tenant).await?;
    let bystander = member_of(&tenant).await?;
    let document = stored_document(&tenant, &uploader).await?;
    document
        .versioned_update()
        .size_bytes(Some(app::downloads::STREAM_LIMIT_BYTES + 1))
        .await?;

    let get = |user: &User| {
        app.get(format!("/documents/{}/file?download=true", document.id))
            .header("Host", &tenant.domain)
            .acting_as(user)
    };

    let response = get(&uploader).await;
    response.assert_redirect();
    let location = response
        .header("location")
        .expect("a redirect has a location")
        .to_string();
    assert!(location.contains(&document.storage_key), "{location}");

    // Access is still checked before any link is made.
    get(&bystander).await.assert_forbidden();

    let log = log_of(&document).await?;
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].action, "downloaded");

    Ok(())
}
