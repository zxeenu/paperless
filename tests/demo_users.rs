use app::features;
use app::models::{
    DynamicPlatformConfig, DynamicTenantConfig, PlatformConfigKey, Tenant, TenantAlias, TenantUser, User, UserAlias,
    UserRole,
};
use laravel::feature;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn platform_organization() -> laravel::Result<Tenant> {
    Tenant::factory()
        .state(|tenant, _| tenant.slug("paperless".to_string()).domain(PLATFORM.to_string()))
        .create()
        .await
}

#[laravel::test]
async fn the_demo_admin_signs_in_with_the_prefilled_password(app: Application) -> laravel::Result<()> {
    let paperless = platform_organization().await?;

    app.command("demo:admin demo@paperless.org --tenant paperless")
        .await
        .assert_successful();
    app.command("demo:users --tenant paperless --count 3")
        .await
        .assert_successful();
    app.command("db:seed permissions").await.assert_successful();

    assert!(feature::active(features::sign_in_prefill).await?);
    let password = DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillPassword)
        .await?
        .expect("a prefilled password");
    app.get("/login")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("prefill_email", "demo@paperless.org")
        .equals("prefill_password", password.as_str());

    let demo = User::query()
        .filter(User::email.eq("demo@paperless.org"))
        .first_or_fail()
        .await?;
    app.post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": "demo@paperless.org", "password": password, "remember": false }))
        .await
        .assert_redirect()
        .assert_authenticated_as(&demo);

    // The organization's Admin, not a platform admin.
    assert!(!demo.is_platform_admin());

    // Sample members haven't set up two-factor, so their password alone signs them in.
    let member = User::query()
        .filter(User::email.ne("demo@paperless.org"))
        .first_or_fail()
        .await?;
    assert!(!member.has_two_factor());
    app.post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": member.email, "password": "password", "remember": false }))
        .await
        .assert_redirect()
        .assert_authenticated_as(&member);

    // Being prefilled doesn't exempt it from two-factor sign-in; the platform's list does.
    app.get("/users")
        .header("Host", PLATFORM)
        .acting_as(&demo)
        .await
        .assert_redirect_to("/settings/two-factor");
    app.command("settings:set two_factor_exempt_emails demo@paperless.org")
        .await
        .assert_successful();
    app.get("/users")
        .header("Host", PLATFORM)
        .acting_as(&demo)
        .await
        .assert_ok();
    assert_eq!(
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(paperless.id))
            .count()
            .await?,
        4
    );

    // A second run keeps the account and its password.
    app.command("demo:admin demo@paperless.org --tenant paperless")
        .await
        .assert_successful();
    assert_eq!(
        DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillPassword)
            .await?
            .as_deref(),
        Some(password.as_str())
    );

    Ok(())
}

#[laravel::test]
async fn the_demo_admin_belongs_only_to_the_organization_on_the_platform_domain(
    app: Application,
) -> laravel::Result<()> {
    Tenant::factory()
        .state(|tenant, _| tenant.slug("acme".to_string()))
        .create()
        .await?;

    app.command("demo:admin demo@paperless.org --tenant acme")
        .await
        .assert_failed()
        .assert_error_output_contains("only the platform domain");
    app.command("demo:admin demo@paperless.org --tenant nowhere")
        .await
        .assert_failed();
    app.command("demo:users --tenant nowhere").await.assert_failed();

    assert_eq!(User::query().count().await?, 0);
    assert!(!feature::active(features::sign_in_prefill).await?);

    Ok(())
}

#[laravel::test]
async fn a_given_password_is_what_the_sign_in_page_fills_in(app: Application) -> laravel::Result<()> {
    platform_organization().await?;

    app.command("demo:admin Demo@Example.com --tenant paperless --password first-one")
        .await
        .assert_successful();
    app.command("demo:admin demo@example.com --tenant paperless --password second-one")
        .await
        .assert_successful();

    app.get("/login")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("prefill_email", "demo@example.com")
        .equals("prefill_password", "second-one");
    app.post("/login")
        .header("Host", PLATFORM)
        .json(json!({ "email": "demo@example.com", "password": "second-one", "remember": false }))
        .await
        .assert_redirect()
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn a_platform_admin_is_never_the_demo_account(app: Application) -> laravel::Result<()> {
    platform_organization().await?;
    let admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    let command = format!("demo:admin {} --tenant paperless --password public", admin.email);

    app.command(command.as_str())
        .await
        .assert_failed()
        .assert_error_output_contains("is a platform admin");
    assert!(
        DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillPassword)
            .await?
            .is_none()
    );
    assert!(!feature::active(features::sign_in_prefill).await?);

    Ok(())
}

#[laravel::test]
async fn sample_members_join_any_organization(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory()
        .state(|tenant, _| tenant.slug("acme".to_string()))
        .create()
        .await?;

    app.command("demo:users --tenant acme --count 4")
        .await
        .assert_successful();

    assert_eq!(
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(acme.id))
            .count()
            .await?,
        4
    );
    // Their emails are at the organization's own domain, made from their names.
    let member_ids = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(acme.id))
        .pluck(TenantUser::user_id)
        .await?;
    let members = User::query().filter(User::id.is_in(member_ids)).get().await?;
    for member in &members {
        assert!(member.email.ends_with(&format!("@{}", acme.domain)), "{}", member.email);
        let local = member.email.split('@').next().unwrap_or_default();
        assert!(
            local
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '.'),
            "{local}"
        );
    }
    assert!(!feature::active(features::sign_in_prefill).await?);

    Ok(())
}

#[laravel::test]
async fn sample_members_can_be_given_another_email_domain(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory()
        .state(|tenant, _| tenant.slug("acme".to_string()))
        .create()
        .await?;

    app.command("demo:users --tenant acme --count 3 --email-domain @Acme.Localhost")
        .await
        .assert_successful();

    let member_ids = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(acme.id))
        .pluck(TenantUser::user_id)
        .await?;
    let members = User::query().filter(User::id.is_in(member_ids)).get().await?;
    assert_eq!(members.len(), 3);
    assert!(members.iter().all(|member| member.email.ends_with("@acme.localhost")));

    Ok(())
}

#[laravel::test]
async fn demo_names_name_the_organization_and_each_member_in_dhivehi(app: Application) -> laravel::Result<()> {
    let paperless = platform_organization().await?;
    app.command("demo:users --tenant paperless --count 3")
        .await
        .assert_successful();
    let members: Vec<_> = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(paperless.id))
        .pluck(TenantUser::user_id)
        .await?;
    UserAlias::set(members[0], "dv", Some("އޭޑާ")).await?;

    app.command("demo:names --tenant paperless --name އެގްބޭސް")
        .await
        .assert_successful();

    assert_eq!(DynamicTenantConfig::extra_languages(paperless.id).await?, ["dv"]);
    assert_eq!(TenantAlias::of(paperless.id).await?["dv"], "އެގްބޭސް");
    // A name someone already wrote is kept.
    assert_eq!(UserAlias::of(members[0]).await?["dv"], "އޭޑާ");
    for member in &members[1..] {
        assert!(UserAlias::of(*member).await?.contains_key("dv"));
    }

    // Running again changes nothing.
    app.command("demo:names --tenant paperless --name އެގްބޭސް")
        .await
        .assert_successful();
    assert_eq!(DynamicTenantConfig::extra_languages(paperless.id).await?, ["dv"]);

    Ok(())
}
