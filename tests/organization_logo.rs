use app::models::{Document, DocumentKind, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn logo_manager(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_of(tenant).await?;
    grant(tenant.id, &user, PermissionName::ManageOrganization).await?;

    Ok(user)
}

async fn upload(app: &Application, tenant: &Tenant, user: &User, logo: Attachment) -> TestResponse {
    app.post("/organization/logo")
        .header("Host", &tenant.domain)
        .acting_as(user)
        .attach("logo", logo)
        .await
}

#[laravel::test]
async fn managers_upload_a_logo_that_anyone_can_load(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    upload(&app, &tenant, &manager, Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_redirect();

    let tenant = Tenant::find_or_fail(tenant.id).await?;
    let logo = Document::find_or_fail(tenant.logo_document_id.expect("the logo was saved")).await?;

    assert_eq!(logo.kind, DocumentKind::Logo);
    assert_eq!(logo.tenant_id, tenant.id);
    assert_eq!(logo.created_by_user_id, Some(manager.id));
    assert!(logo.upload_ended.is_some());
    assert!(logo.sha256.is_some());
    disk.assert_exists(&logo.storage_key).await;

    // The login page shows it before anyone signs in.
    app.get("/organization/logo")
        .header("Host", &tenant.domain)
        .await
        .assert_ok();

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Login")
        .equals("organization_name", tenant.name.clone())
        .equals("logo_url", format!("/organization/logo?v={}", logo.id));

    Ok(())
}

#[laravel::test]
async fn a_new_logo_retires_the_old_one(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    upload(&app, &tenant, &manager, Attachment::fake_image("first.png", 64, 64)).await;
    let first = Tenant::find_or_fail(tenant.id).await?.logo_document_id.expect("a logo");

    upload(&app, &tenant, &manager, Attachment::fake_image("second.png", 64, 64)).await;
    let second = Tenant::find_or_fail(tenant.id).await?.logo_document_id.expect("a logo");

    assert_ne!(first, second);

    let first = Document::find_or_fail(first).await?;
    assert!(first.deleted_at.is_some());
    assert_eq!(first.deleted_by_user_id, Some(manager.id));

    Ok(())
}

#[laravel::test]
async fn removing_the_logo_retires_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    upload(&app, &tenant, &manager, Attachment::fake_image("logo.png", 64, 64)).await;
    let logo = Tenant::find_or_fail(tenant.id).await?.logo_document_id.expect("a logo");

    app.delete("/organization/logo")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    assert!(Document::find_or_fail(logo).await?.deleted_at.is_some());

    app.get("/organization/logo")
        .header("Host", &tenant.domain)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_managers_change_the_logo(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    upload(&app, &tenant, &member, Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_forbidden();

    app.delete("/organization/logo")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);

    Ok(())
}

#[laravel::test]
async fn logos_must_be_images(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    upload(&app, &tenant, &manager, Attachment::fake("logo.png", 10)).await;
    upload(
        &app,
        &tenant,
        &manager,
        Attachment::from_data(r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#, "logo.svg"),
    )
    .await;

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    assert!(
        Document::query()
            .filter(Document::kind.eq(DocumentKind::Logo))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn the_login_page_names_the_organization_without_a_logo(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Login")
        .equals("organization_name", tenant.name.clone())
        .equals("logo_url", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_organization_page_is_for_managers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;
    let member = member_of(&tenant).await?;
    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(member.id)
        .create()
        .await?;

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/Show")
        .equals("organization.name", tenant.name.clone())
        .equals("organization.domain", tenant.domain.clone())
        .equals("stats.members", 2_u64)
        .equals("stats.documents", 1_u64);

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

const PLATFORM: &str = "platform.paperless.test";

#[laravel::test]
async fn platform_admins_change_any_organizations_logo(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let path = format!("/platform/tenants/{}/logo", tenant.id);

    app.post(&path)
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .attach("logo", Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_redirect();

    let logo = Tenant::find_or_fail(tenant.id).await?.logo_document_id.expect("a logo");
    let document = Document::find_or_fail(logo).await?;
    assert_eq!(document.tenant_id, tenant.id);
    assert_eq!(document.created_by_user_id, Some(admin.id));

    app.get(&path)
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok();

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tenants.0.logo_url", format!("{path}?v={logo}"));

    app.delete(&path)
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    assert!(Document::find_or_fail(logo).await?.deleted_at.is_some());

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_use_the_platform_logo_routes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    // Even holding the permission in the organization doesn't open the platform's routes.
    let manager = logo_manager(&tenant).await?;
    let path = format!("/platform/tenants/{}/logo", tenant.id);

    app.post(&path)
        .header("Host", PLATFORM)
        .acting_as(&manager)
        .attach("logo", Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_forbidden();

    app.delete(&path)
        .header("Host", PLATFORM)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.get(&path)
        .header("Host", PLATFORM)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);

    Ok(())
}
