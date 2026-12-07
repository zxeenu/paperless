use app::models::{Tenant, TenantUser, User};
use laravel::testing::prelude::*;

const PAGES: [(&str, &str, &str); 5] = [
    ("/", "Overview", "Overview"),
    ("/workflows", "Workflows/Index", "Workflows"),
    ("/signatures", "Signatures/Index", "Signatures"),
    ("/folders", "Folders/Index", "Folders"),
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
