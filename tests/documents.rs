use app::models::{User, tenant::Tenant, tenant_user::TenantUser};
use laravel::str;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_download_documents(app: Application) {
    let document_id = str::uuid();

    app.get(&format!("/documents/{document_id}/download-link"))
        .await
        .assert_redirect();
}

#[laravel::test]
async fn authenticated_users_without_tenant_context_cannot_download_documents(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let document_id = str::uuid();

    app.get(&format!("/documents/{document_id}/download-link"))
        .header("Host", "unknown-tenant.test")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn tenant_members_cannot_download_nonexistent_documents(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document_id = str::uuid();

    app.get(&format!("/documents/{document_id}/download-link"))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn invalid_document_ids_return_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    app.get("/documents/not-a-uuid/download-link")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}
