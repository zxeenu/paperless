use app::models::{PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::testing::prelude::*;

const PAGES: [(&str, &str, &str); 6] = [
    ("/dashboard", "Overview", "Overview"),
    ("/workflows", "Workflows/Index", "Workflows"),
    ("/signatures", "Signatures/Index", "Signatures"),
    ("/folders", "Folders/Index", "Folders"),
    ("/users", "Users/Index", "Users"),
    ("/settings", "Settings/Index", "Settings"),
];

#[laravel::test]
async fn members_can_open_every_page_in_the_sidebar(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    grant(tenant.id, &user, PermissionName::ViewUsers).await?;

    for (path, component, title) in PAGES {
        app.get(path)
            .header("Host", &tenant.domain)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component)
            .equals("title", title);
    }

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_log_in(app: Application) {
    for (path, _, _) in PAGES {
        app.get(path).await.assert_redirect();
    }
}

#[laravel::test]
async fn pages_share_the_signed_in_user_and_their_organization(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    // Pages subscribe to the organization's and the user's channels with these.
    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("user_id", user.id.to_string())
        .equals("tenant_id", tenant.id.to_string());

    Ok(())
}

#[laravel::test]
async fn an_organization_is_only_shared_with_its_members(app: Application) -> laravel::Result<()> {
    let outsider = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    // The refusal is an Inertia error page, which carries the shared props too.
    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&outsider)
        .await
        .assert_forbidden()
        .assert_inertia()
        .component("Error")
        .equals("tenant_id", serde_json::Value::Null);

    Ok(())
}
