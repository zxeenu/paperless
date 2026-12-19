use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use std::collections::BTreeMap;

use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::DynamicTenantConfig;

/// Which way a language's text runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LanguageDirection {
    Ltr,
    Rtl,
}

/// A language organizations may use besides English, which is built in and always on.
#[model]
pub struct Language {
    pub id: uuid::Uuid,
    /// Such as `dv`; never changes once added, since saved names refer to it.
    pub code: String,
    /// In English, such as `Dhivehi`.
    pub name: String,
    /// In the language itself, such as `ދިވެހި`.
    pub native_name: String,
    #[default]
    pub direction: LanguageDirection,
    /// Turned off, it's offered nowhere, but what was written in it is kept.
    #[default]
    pub enabled: bool,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Language {
    /// English's code. It isn't a row: it's the base every organization has.
    pub const ENGLISH: &'static str = "en";

    /// Whether `code` is shaped like a language code: two or three letters, then any number of
    /// `-` and two to eight letters or digits, all lowercase: `dv`, `pt-br`, `zh-hant`.
    pub fn is_code(code: &str) -> bool {
        let mut parts = code.split('-');
        let primary = parts.next().unwrap_or_default();

        (2..=3).contains(&primary.len())
            && primary.chars().all(|c| c.is_ascii_lowercase())
            && parts.all(|part| {
                (2..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            })
    }

    /// The codes of the languages that are turned on, English left out.
    pub async fn enabled_codes() -> laravel::Result<Vec<String>> {
        Language::query()
            .filter(Language::enabled.eq(true))
            .pluck(Language::code)
            .await
    }
}

impl Language {
    /// The languages besides English the organization's audit trails are written in.
    pub async fn of_audit_trail(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Language>> {
        let codes: Vec<String> = DynamicTenantConfig::audit_trail_languages(tenant_id)
            .await?
            .into_iter()
            .filter(|code| code != Language::ENGLISH)
            .collect();
        if codes.is_empty() {
            return Ok(Vec::new());
        }

        Language::query().filter(Language::code.is_in(&codes)).get().await
    }

    /// The names of `languages`, as a sentence lists them: "Dhivehi", "Dhivehi and Arabic".
    pub fn names(languages: &[Language]) -> String {
        let names: Vec<&str> = languages.iter().map(|language| language.name.as_str()).collect();
        match names.split_last() {
            Some((last, [])) => last.to_string(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    }

    /// The languages an organization uses besides English that are turned on, in its order.
    pub async fn of_organization(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Language>> {
        let codes = DynamicTenantConfig::extra_languages(tenant_id).await?;
        let mut languages = Language::query().filter(Language::code.is_in(&codes)).get().await?;
        languages.sort_by_key(|language| codes.iter().position(|code| *code == language.code));

        Ok(languages)
    }
}

/// A name in one of the organization's languages, as a form shows it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct AliasField {
    pub code: String,
    /// The language in English, such as `Dhivehi`.
    pub language: String,
    /// The language in itself, such as `ދިވެހި`.
    pub native_name: String,
    pub direction: LanguageDirection,
    /// The name written in it so far; empty when there's none.
    pub name: String,
}

impl AliasField {
    /// A field for each of `languages`, filled from `names` by language code.
    pub fn list(languages: &[Language], names: &BTreeMap<String, String>) -> Vec<AliasField> {
        languages
            .iter()
            .map(|language| AliasField {
                code: language.code.clone(),
                language: language.name.clone(),
                native_name: language.native_name.clone(),
                direction: language.direction,
                name: names.get(&language.code).cloned().unwrap_or_default(),
            })
            .collect()
    }
}

#[factory(Language)]
pub struct LanguageFactory;

impl LanguageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Language> {
        let code = format!("x{}", &fake.uuid().simple().to_string()[..6]);
        create!(Language {
            name: format!("Language {code}"),
            native_name: format!("Language {code}"),
            code: code,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn language_codes_are_lowercase_with_optional_subtags() {
        for code in ["dv", "ara", "pt-br", "zh-hant"] {
            assert!(Language::is_code(code), "{code}");
        }
        for code in ["", "d", "dhiv", "DV", "dv-", "dv_mv", "d1", "pt-b", "en-toolongtag"] {
            assert!(!Language::is_code(code), "{code}");
        }
    }
}
