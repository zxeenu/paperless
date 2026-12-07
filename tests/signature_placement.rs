use app::models::{Document, Tenant, TenantUser, User};
use laravel::testing::prelude::*;

async fn tenant_member() -> laravel::Result<(User, Tenant)> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok((user, tenant))
}

#[laravel::test]
async fn tenant_members_can_place_signatures_on_their_documents(app: Application) -> laravel::Result<()> {
    let (user, tenant) = tenant_member().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    app.get(format!("/documents/{}/signature-placement", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/SignaturePlacement")
        .equals("document.id", document.id.to_string())
        .equals("document.original_filename", document.original_filename);

    Ok(())
}

#[laravel::test]
async fn documents_of_another_tenant_are_not_found(app: Application) -> laravel::Result<()> {
    let (user, tenant) = tenant_member().await?;
    let document = Document::factory().create().await?;

    app.get(format!("/documents/{}/signature-placement", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}
