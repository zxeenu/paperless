use app::models::{User, tenant::Tenant, tenant_user::TenantUser};
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_landing_page(app: Application) {
    app.get("/").await.assert_ok().assert_inertia().component("Landing");
}

#[laravel::test]
async fn signed_in_members_go_from_the_landing_page_to_their_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    app.get("/")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn the_login_page_is_accessible_to_guests(app: Application) {
    app.get("/login").await.assert_ok();
}

#[laravel::test]
async fn authenticated_tenant_members_can_access_the_documents_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok();

    Ok(())
}
