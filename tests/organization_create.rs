use app::models::{Role, RoleAssignment, Tenant, TenantPermission, TenantUser, User};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn the_console_creates_an_organization_with_its_admin(app: Application) -> laravel::Result<()> {
    app.command("platform:admin ada@paperless.test --name Ada --password correct-horse")
        .await
        .assert_successful()
        .assert_output_missing("shown only once");
    let ada = User::query()
        .filter(User::email.eq("ada@paperless.test"))
        .first_or_fail()
        .await?;

    app.command("organization:create Acme --slug acme --domain acme.paperless.test --admin ada@paperless.test")
        .await
        .assert_successful();
    // Again, as a setup script would: nothing is duplicated.
    app.command("organization:create Acme --slug acme --domain acme.paperless.test --admin ada@paperless.test")
        .await
        .assert_successful();

    let acme = Tenant::query().filter(Tenant::slug.eq("acme")).first_or_fail().await?;
    assert_eq!(Tenant::query().count().await?, 1);
    assert!(
        TenantPermission::query()
            .filter(TenantPermission::tenant_id.eq(acme.id))
            .exists()
            .await?
    );
    assert_eq!(
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(acme.id))
            .count()
            .await?,
        1
    );
    let admin_role = Role::admin(acme.id).await?.expect("an Admin role");
    assert_eq!(
        RoleAssignment::query()
            .filter(RoleAssignment::role_id.eq(admin_role.id) & RoleAssignment::user_id.eq(ada.id))
            .count()
            .await?,
        1
    );

    app.post("/login")
        .header("Host", "acme.paperless.test")
        .json(json!({ "email": "ada@paperless.test", "password": "correct-horse", "remember": false }))
        .await
        .assert_redirect()
        .assert_authenticated_as(&ada);

    Ok(())
}

#[laravel::test]
async fn organizations_need_a_free_domain_and_a_known_admin(app: Application) -> laravel::Result<()> {
    let taken = Tenant::factory().create().await?;

    let command = format!("organization:create Acme --slug acme --domain {}", taken.domain);
    app.command(command.as_str()).await.assert_failed();
    app.command("organization:create Acme --slug acme --domain acme.paperless.test --admin nobody@paperless.test")
        .await
        .assert_failed();

    assert_eq!(Tenant::query().count().await?, 1);

    Ok(())
}

/// The steps of `setup:fresh:dev` after migrating and provisioning storage, in its order.
#[laravel::test]
async fn the_development_setup_steps_fit_together(app: Application) -> laravel::Result<()> {
    for step in [
        "db:seed permissions",
        "platform:admin admin@paperless.org --name Dev --password password@123",
        "organization:create PAPERLESS --slug paperless --domain platform.paperless.test --admin admin@paperless.org",
        "organization:create Acme --slug acme --domain acme.platform.paperless.test --admin admin@paperless.org",
        "demo:admin demo@paperless.org --tenant paperless --password password",
        "demo:users --tenant paperless --count 10",
        "demo:users --tenant acme --count 10",
        "settings:defaults --tenants",
        "feature:enable registration",
        "feature:enable telegram",
        "feature:enable ops_telegram",
        "feature:enable telegram_server_name",
        "settings:set telegram_server_name testing",
    ] {
        app.command(step).await.assert_successful();
    }

    let demo = User::query()
        .filter(User::email.eq("demo@paperless.org"))
        .first_or_fail()
        .await?;
    app.get("/users")
        .header("Host", "platform.paperless.test")
        .acting_as(&demo)
        .await
        .assert_ok();
    let admin = User::query()
        .filter(User::email.eq("admin@paperless.org"))
        .first_or_fail()
        .await?;
    app.post("/login")
        .header("Host", "acme.platform.paperless.test")
        .json(json!({ "email": "admin@paperless.org", "password": "password@123", "remember": false }))
        .await
        .assert_redirect()
        .assert_authenticated_as(&admin);

    Ok(())
}
