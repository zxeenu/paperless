// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{Role, RoleAssignment, Tenant, TenantPermission, TenantUser, User};
use app::notifications::NotificationEmail;
use laravel::mail;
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
    let platform = "platform.paperless.test";
    for step in [
        "db:seed permissions",
        "platform:admin platform.admin@eggbase.net --name Platform --password password",
        "platform:admin demo.platform.admin@eggbase.net --name Demo --password password",
        "organization:create Eggbase --slug eggbase --domain platform.paperless.test --admin platform.admin@eggbase.net",
        "organization:create Acme --slug acme --domain acme.platform.paperless.test",
        "user:create admin@acme.localhost --name Acme --tenant acme --password password",
        "organization:create Acme --slug acme --domain acme.platform.paperless.test --admin admin@acme.localhost",
        "user:create admin@eggbase.net --name Admin --tenant eggbase --password password",
        "organization:create Eggbase --slug eggbase --domain platform.paperless.test --admin admin@eggbase.net",
        "organization:create Eggbase --slug eggbase --domain platform.paperless.test --admin demo.platform.admin@eggbase.net",
        "user:create user@eggbase.net --name User --tenant eggbase --password password",
        "user:create demo.user@eggbase.net --name Demo --tenant eggbase --password password",
        "demo:admin demo.admin@eggbase.net --tenant eggbase --password password",
        "demo:users --tenant eggbase --count 10",
        "demo:users --tenant acme --count 10",
        "settings:defaults",
        "settings:set two_factor_exempt_emails demo.user@eggbase.net,demo.admin@eggbase.net,demo.platform.admin@eggbase.net",
        "feature:enable registration",
        "feature:enable billing",
        "organization:plan eggbase Unlimited",
        "feature:enable telegram",
        "feature:enable ops_telegram",
        "feature:enable telegram_server_name",
        "settings:set telegram_server_name testing",
    ] {
        app.command(step).await.assert_successful();
    }

    let account = async |email: &str| User::query().filter(User::email.eq(email)).first_or_fail().await;

    // Everyone signs in with the password; none has two-factor yet.
    for (email, host) in [
        ("platform.admin@eggbase.net", platform),
        ("admin@acme.localhost", "acme.platform.paperless.test"),
        ("admin@eggbase.net", platform),
        ("user@eggbase.net", platform),
        ("demo.user@eggbase.net", platform),
        ("demo.admin@eggbase.net", platform),
        ("demo.platform.admin@eggbase.net", platform),
    ] {
        app.post("/login")
            .header("Host", host)
            .json(json!({ "email": email, "password": "password", "remember": false }))
            .await
            .assert_redirect()
            .assert_authenticated_as(&account(email).await?);
    }

    // The admins are sent to set it up first; the member and the demo accounts carry on.
    app.get("/platform/users")
        .header("Host", platform)
        .acting_as(&account("platform.admin@eggbase.net").await?)
        .await
        .assert_redirect_to("/settings/two-factor");
    // The demo platform admin is in Eggbase too, so sees both.
    for path in ["/platform/users", "/users"] {
        app.get(path)
            .header("Host", platform)
            .acting_as(&account("demo.platform.admin@eggbase.net").await?)
            .await
            .assert_ok();
    }
    app.get("/users")
        .header("Host", platform)
        .acting_as(&account("admin@eggbase.net").await?)
        .await
        .assert_redirect_to("/settings/two-factor");
    app.get("/users")
        .header("Host", platform)
        .acting_as(&account("demo.admin@eggbase.net").await?)
        .await
        .assert_ok();
    for email in ["user@eggbase.net", "demo.user@eggbase.net"] {
        app.get("/dashboard")
            .header("Host", platform)
            .acting_as(&account(email).await?)
            .await
            .assert_ok();
    }

    let eggbase = Tenant::query()
        .filter(Tenant::slug.eq("eggbase"))
        .first_or_fail()
        .await?;
    let (_, plan, _) = app::billing::limits(eggbase.id).await?;
    assert!(plan.unlimited, "the platform's own organization is on Unlimited");

    app.get("/login")
        .header("Host", platform)
        .await
        .assert_inertia()
        .equals("prefill_email", "demo.admin@eggbase.net")
        .equals("prefill_password", "password");

    Ok(())
}

#[laravel::test]
async fn names_from_the_console_are_cleaned_too(app: Application) -> laravel::Result<()> {
    app.command("organization:create Acme\u{200B}\u{202E}Corp --slug acme --domain acme.paperless.test")
        .await
        .assert_successful();
    let acme = Tenant::query().filter(Tenant::slug.eq("acme")).first_or_fail().await?;
    assert_eq!(acme.name, "AcmeCorp");

    app.command("organization:create \u{200B} --slug empty --domain empty.paperless.test")
        .await
        .assert_failed();
    assert!(!Tenant::query().filter(Tenant::slug.eq("empty")).exists().await?);

    Ok(())
}

#[laravel::test(app = app::testing::production)]
async fn the_development_setup_refuses_to_run_in_production(app: Application) -> laravel::Result<()> {
    // It makes accounts whose password is `password`.
    app.command("setup:fresh:dev")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("use `setup:fresh:prod` in production");

    Ok(())
}

#[laravel::test]
async fn the_console_sends_a_test_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.command("mail:test ops@paperless.test")
        .await
        .assert_successful()
        .assert_error_output_contains("Sent to ops@paperless.test.");

    mail.assert_sent_times::<NotificationEmail>(1);

    Ok(())
}
