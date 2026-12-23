#![allow(clippy::disallowed_methods)]

use app::models::{Language, LanguageDirection, User};
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn dhivehi() -> laravel::Result<Language> {
    Ok(Language::query()
        .filter(Language::code.eq("dv"))
        .first()
        .await?
        .expect("Dhivehi comes with the database"))
}

#[laravel::test]
async fn platform_admins_see_the_languages_besides_english(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let member = User::factory().create().await?;

    app.get("/platform/languages")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Languages/Index")
        .equals("languages.0.code", "dv")
        .equals("languages.0.native_name", "ދިވެހި")
        .equals("languages.0.direction", "rtl")
        .equals("languages.0.enabled", true);

    app.get("/platform/languages")
        .header("Host", PLATFORM)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn platform_admins_add_languages_with_a_new_code(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let add = |body: serde_json::Value| {
        app.post("/platform/languages")
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(body)
    };

    add(json!({ "code": "AR", "name": "Arabic", "native_name": "العربية", "direction": "rtl" }))
        .await
        .assert_redirect();
    let arabic = Language::query()
        .filter(Language::code.eq("ar"))
        .first()
        .await?
        .expect("added, its code lowercased");
    assert_eq!(arabic.direction, LanguageDirection::Rtl);
    assert!(arabic.enabled);

    for code in ["dv", "en", "dhivehi", "dv_mv"] {
        add(json!({ "code": code, "name": "Another", "native_name": "Another", "direction": "ltr" }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["code"]);
    }

    Ok(())
}

#[laravel::test]
async fn turning_a_language_off_keeps_it(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let dhivehi = dhivehi().await?;

    app.patch(format!("/platform/languages/{}", dhivehi.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({
            "name": "Dhivehi",
            "native_name": "ދިވެހި",
            "direction": "rtl",
            "enabled": false,
        }))
        .await
        .assert_redirect();

    assert!(!self::dhivehi().await?.enabled);
    assert!(Language::enabled_codes().await?.is_empty());

    Ok(())
}
