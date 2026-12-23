#![allow(clippy::disallowed_methods)]

use app::models::{
    ConfigKey, DynamicTenantConfig, Language, PermissionName, Tenant, TenantAlias, User, UserAlias, UserLog,
};
use app::testing::{member_of, member_with};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// An organization that uses Dhivehi besides English.
async fn using_dhivehi() -> laravel::Result<Tenant> {
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory().create().await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::ExtraLanguages, json!(["dv"]), admin.id).await?;
    Ok(tenant)
}

fn aliases(code: &str, name: &str) -> Value {
    json!({ "aliases": [{ "code": code, "name": name }] })
}

#[laravel::test]
async fn people_write_their_own_name_in_their_organizations_languages(app: Application) -> laravel::Result<()> {
    let acme = using_dhivehi().await?;
    let ada = member_of(&acme).await?;
    let save = |body: Value| {
        app.put("/settings/aliases")
            .header("Host", &acme.domain)
            .acting_as(&ada)
            .json(body)
    };

    save(aliases("dv", "  އޭޑާ  ")).await.assert_redirect();
    assert_eq!(UserAlias::of(ada.id).await?.get("dv").map(String::as_str), Some("އޭޑާ"));

    let log = UserLog::query()
        .filter(UserLog::user_id.eq(ada.id) & UserLog::action.eq("aliases.updated"))
        .first()
        .await?
        .expect("the change is in their log");
    assert_eq!(log.details(), ["Name in Dhivehi: none → އޭޑާ"]);

    app.get("/settings")
        .header("Host", &acme.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("aliases.0.code", "dv")
        .equals("aliases.0.direction", "rtl")
        .equals("aliases.0.name", "އޭޑާ");

    // Only languages the organization uses, even ones that are turned on.
    Language::factory()
        .state(|language, _| language.code("ar"))
        .create()
        .await?;
    save(aliases("ar", "Ada"))
        .await
        .assert_unprocessable()
        .assert_invalid(&["aliases.ar"]);

    // An empty name removes it.
    save(aliases("dv", " ")).await.assert_redirect();
    assert!(UserAlias::of(ada.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_persons_names_follow_them_to_every_organization_that_uses_the_language(
    app: Application,
) -> laravel::Result<()> {
    let acme = using_dhivehi().await?;
    let globex = using_dhivehi().await?;
    let english_only = Tenant::factory().create().await?;
    let ada = User::factory()
        .member_of(acme.id)
        .member_of(globex.id)
        .member_of(english_only.id)
        .create()
        .await?;

    app.put("/settings/aliases")
        .header("Host", &acme.domain)
        .acting_as(&ada)
        .json(aliases("dv", "އޭޑާ"))
        .await
        .assert_redirect();

    app.get("/settings")
        .header("Host", &globex.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("aliases.0.name", "އޭޑާ");
    app.get("/settings")
        .header("Host", &english_only.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("aliases", json!([]));
    app.put("/settings/aliases")
        .header("Host", &english_only.domain)
        .acting_as(&ada)
        .json(aliases("dv", "Ada"))
        .await
        .assert_unprocessable()
        .assert_invalid(&["aliases.dv"]);
    assert_eq!(UserAlias::of(ada.id).await?.get("dv").map(String::as_str), Some("އޭޑާ"));

    Ok(())
}

#[laravel::test]
async fn those_who_manage_the_organization_name_it_in_its_languages(app: Application) -> laravel::Result<()> {
    let acme = using_dhivehi().await?;
    let manager = member_with(&acme, &[PermissionName::ManageOrganization]).await?;
    let member = member_of(&acme).await?;

    app.put("/organization/aliases")
        .header("Host", &acme.domain)
        .acting_as(&member)
        .json(aliases("dv", "އެކްމީ"))
        .await
        .assert_forbidden();
    assert!(TenantAlias::of(acme.id).await?.is_empty());

    app.put("/organization/aliases")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .json(aliases("dv", "އެކްމީ"))
        .await
        .assert_redirect();

    app.get("/organization")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("aliases.0.code", "dv")
        .equals("aliases.0.name", "އެކްމީ");

    Ok(())
}
