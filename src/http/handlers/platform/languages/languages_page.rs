use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{Language, LanguageDirection};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformLanguagesPageProps {
    pub title: String,
    /// Every language besides English, by name.
    pub languages: Vec<LanguageItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LanguageItem {
    pub id: uuid::Uuid,
    pub code: String,
    pub name: String,
    pub native_name: String,
    pub direction: LanguageDirection,
    pub enabled: bool,
}

/// The languages organizations may use besides English, for platform admins to add and turn on
/// or off.
#[get(path = "/platform/languages", group = Platform, props = PlatformLanguagesPageProps)]
pub async fn handler() -> laravel::Result<Page> {
    let languages = Language::query()
        .order_by(Language::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|language| LanguageItem {
            id: language.id,
            code: language.code,
            name: language.name,
            native_name: language.native_name,
            direction: language.direction,
            enabled: language.enabled,
        })
        .collect();

    Ok(inertia::render(
        "Platform/Languages/Index",
        PlatformLanguagesPageProps {
            title: "Languages".to_string(),
            languages,
        },
    ))
}
