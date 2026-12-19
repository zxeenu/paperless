#![allow(clippy::disallowed_methods)]

use app::features;
use app::models::{DynamicTenantConfig, Language, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::feature::HasFeatures as _;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PLATFORM: &str = "platform.paperless.test";
const KEY: &str = "languages.extra";

async fn manager_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    grant(tenant.id, &user, PermissionName::ManageOrganization).await?;

    Ok(user)
}

async fn choose(app: &Application, tenant: &Tenant, manager: &User, value: Value) -> TestResponse {
    app.put(format!("/organization/configs/{KEY}"))
        .header("Host", &tenant.domain)
        .acting_as(manager)
        .json(json!({ "value": value }))
        .await
}

async fn dhivehi() -> laravel::Result<Language> {
    Ok(Language::query()
        .filter(Language::code.eq("dv"))
        .first()
        .await?
        .expect("Dhivehi comes with the database"))
}

#[laravel::test]
async fn organizations_choose_from_the_languages_that_are_turned_on(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    let off = Language::factory()
        .state(|language, _| language.code("ar").enabled(false))
        .create()
        .await?;

    assert!(DynamicTenantConfig::extra_languages(acme.id).await?.is_empty());

    for refused in [
        json!(["en"]),
        json!(["dv", "dv"]),
        json!(["xx"]),
        json!([off.code]),
        json!("dv"),
    ] {
        choose(&app, &acme, &manager, refused.clone())
            .await
            .assert_status(422)
            .assert_invalid(&["value"]);
    }

    choose(&app, &acme, &manager, json!(["dv"])).await.assert_redirect();
    assert_eq!(DynamicTenantConfig::extra_languages(acme.id).await?, ["dv"]);

    // The organization page offers only the languages that are on.
    app.get("/organization")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .satisfies("configs", |configs: Value| {
            let languages = configs
                .as_array()
                .and_then(|configs| configs.iter().find(|config| config["key"] == KEY))
                .expect("the setting is listed");
            languages["type"] == "language_list"
                && languages["value"] == json!(["dv"])
                && languages["choices"] == json!([{ "value": "dv", "label": "Dhivehi (ދިވެހި)" }])
        });

    Ok(())
}

#[laravel::test]
async fn a_language_turned_off_is_kept_but_no_longer_counts(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    choose(&app, &acme, &manager, json!(["dv"])).await.assert_redirect();

    let mut dhivehi = dhivehi().await?;
    dhivehi.update().enabled(false).await?;

    assert!(DynamicTenantConfig::extra_languages(acme.id).await?.is_empty());
    assert_eq!(
        DynamicTenantConfig::current(acme.id, app::models::ConfigKey::ExtraLanguages).await?,
        json!(["dv"])
    );

    dhivehi.update().enabled(true).await?;
    assert_eq!(DynamicTenantConfig::extra_languages(acme.id).await?, ["dv"]);

    // The platform can't set a language that's off either.
    dhivehi.update().enabled(false).await?;
    app.put(format!("/platform/config-rules/{KEY}"))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": ["dv"], "overridable": false }))
        .await
        .assert_status(422)
        .assert_invalid(&["value"]);

    Ok(())
}

async fn set(app: &Application, tenant: &Tenant, manager: &User, key: &str, value: Value) -> TestResponse {
    app.put(format!("/organization/configs/{key}"))
        .header("Host", &tenant.domain)
        .acting_as(manager)
        .json(json!({ "value": value }))
        .await
}

#[laravel::test]
async fn audit_trails_and_notifications_use_english_unless_a_language_the_organization_uses_is_chosen(
    app: Application,
) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    let trail = || DynamicTenantConfig::audit_trail_languages(acme.id);
    let notifications = || DynamicTenantConfig::notification_language(acme.id);

    assert_eq!(trail().await?, ["en"]);
    assert_eq!(notifications().await?, "en");

    // Notification languages stay hidden until the platform offers them.
    set(&app, &acme, &manager, "notifications.mode", json!("language"))
        .await
        .assert_not_found();
    let admin = User::factory().admin().create().await?;
    for key in ["notifications.mode", "notifications.language"] {
        app.put(format!("/platform/config-rules/{key}"))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "value": if key == "notifications.mode" { json!("english") } else { json!("") }, "overridable": true }))
            .await
            .assert_redirect();
    }

    // A mode that needs a language, with none chosen yet.
    set(&app, &acme, &manager, "audit_trail.mode", json!("both"))
        .await
        .assert_redirect();
    set(&app, &acme, &manager, "notifications.mode", json!("language"))
        .await
        .assert_redirect();
    assert_eq!(trail().await?, ["en"]);
    assert_eq!(notifications().await?, "en");

    // Chosen, but not a language the organization uses yet.
    set(&app, &acme, &manager, "audit_trail.language", json!("dv"))
        .await
        .assert_redirect();
    set(&app, &acme, &manager, "notifications.language", json!("dv"))
        .await
        .assert_redirect();
    assert_eq!(trail().await?, ["en"]);

    choose(&app, &acme, &manager, json!(["dv"])).await.assert_redirect();
    assert_eq!(trail().await?, ["en", "dv"]);
    assert_eq!(notifications().await?, "dv");

    set(&app, &acme, &manager, "audit_trail.mode", json!("language"))
        .await
        .assert_redirect();
    assert_eq!(trail().await?, ["dv"]);

    // Stopping using it goes back to English, keeping the choice.
    choose(&app, &acme, &manager, json!([])).await.assert_redirect();
    assert_eq!(trail().await?, ["en"]);
    assert_eq!(notifications().await?, "en");

    Ok(())
}

#[laravel::test]
async fn the_language_modes_take_only_their_own_options(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    let admin = User::factory().admin().create().await?;
    app.put("/platform/config-rules/notifications.mode")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "value": "english", "overridable": true }))
        .await
        .assert_redirect();

    for (key, value) in [
        ("audit_trail.mode", json!("french")),
        ("audit_trail.mode", json!(true)),
        // Notifications have no "both": one language reaches each person.
        ("notifications.mode", json!("both")),
        ("audit_trail.language", json!("en")),
        ("audit_trail.language", json!("xx")),
        ("audit_trail.language", json!(["dv"])),
    ] {
        set(&app, &acme, &manager, key, value)
            .await
            .assert_status(422)
            .assert_invalid(&["value"]);
    }

    app.get("/organization")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .satisfies("configs", |configs: Value| {
            let find = |key: &str| {
                configs
                    .as_array()
                    .and_then(|configs| configs.iter().find(|config| config["key"] == key))
                    .cloned()
                    .unwrap_or_default()
            };
            let mode = find("notifications.mode");
            let language = find("audit_trail.language");
            mode["type"] == "choice"
                && mode["value"] == "english"
                && mode["choices"]
                    == json!([
                        { "value": "english", "label": "English" },
                        { "value": "language", "label": "The chosen language" },
                    ])
                && language["type"] == "language"
                && language["value"] == ""
                && language["choices"] == json!([{ "value": "dv", "label": "Dhivehi (ދިވެހި)" }])
        });

    Ok(())
}

#[laravel::test]
async fn the_organization_page_says_whether_audit_trails_can_be_in_other_languages(
    app: Application,
) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = manager_of(&acme).await?;
    let page = || {
        app.get("/organization")
            .header("Host", &acme.domain)
            .acting_as(&manager)
    };

    page()
        .await
        .assert_inertia()
        .equals("audit_trail_languages_available", true);

    acme.features().deactivate(features::typst_audit_trail).await?;
    page()
        .await
        .assert_inertia()
        .equals("audit_trail_languages_available", false);

    Ok(())
}
