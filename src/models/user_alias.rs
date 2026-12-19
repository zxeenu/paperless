use std::collections::BTreeMap;

use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;

use crate::models::{Language, User};

/// A person's name written in another language, one per language. Only they set it.
#[model]
pub struct UserAlias {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    /// A `languages.code`.
    pub language_code: String,
    pub name: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl UserAlias {
    /// The person's names by language code, in every language they've written one.
    pub async fn of(user_id: uuid::Uuid) -> laravel::Result<BTreeMap<String, String>> {
        Ok(UserAlias::query()
            .filter(UserAlias::user_id.eq(user_id))
            .get()
            .await?
            .into_iter()
            .map(|alias| (alias.language_code, alias.name))
            .collect())
    }

    /// Refuses (`409`) someone without a name in each language besides English among an audit
    /// trail's `languages`, since every signed copy records who decided.
    pub async fn ensure_named_for_audit_trail(user_id: uuid::Uuid, languages: &[String]) -> laravel::Result<()> {
        let missing = UserAlias::missing_for_audit_trail(user_id, languages).await?;

        if !missing.is_empty() {
            laravel::abort!(
                laravel::http::StatusCode::CONFLICT,
                "Add your name in {} under Settings → Profile first: this organization's signed copies record it.",
                Language::names(&missing)
            );
        }

        Ok(())
    }

    /// The languages besides English among an audit trail's `languages` that the person has no
    /// name in.
    pub async fn missing_for_audit_trail(user_id: uuid::Uuid, languages: &[String]) -> laravel::Result<Vec<Language>> {
        let names = UserAlias::of(user_id).await?;

        Ok(Language::of_audit_trail(languages)
            .await?
            .into_iter()
            .filter(|language| !names.contains_key(&language.code))
            .collect())
    }

    /// The person's names in `languages`, by language code, as a history record keeps them
    /// (`{"dv": "…"}`); `None` when there are none.
    pub async fn recorded(user_id: uuid::Uuid, languages: &[String]) -> laravel::Result<Option<serde_json::Value>> {
        Ok(recorded(UserAlias::of(user_id).await?, languages))
    }

    /// Sets the person's name in `code`, or with `None` removes it.
    pub async fn set(user_id: uuid::Uuid, code: &str, name: Option<&str>) -> laravel::Result<()> {
        let existing = UserAlias::query()
            .filter(UserAlias::user_id.eq(user_id) & UserAlias::language_code.eq(code))
            .first()
            .await?;

        match (existing, name) {
            (Some(mut alias), Some(name)) => {
                alias.update().name(name.to_string()).await?;
            }
            (Some(alias), None) => {
                UserAlias::query().filter(UserAlias::id.eq(alias.id)).delete().await?;
            }
            (None, Some(name)) => {
                create!(UserAlias {
                    user_id: user_id,
                    language_code: code,
                    name: name,
                })
                .await?;
            }
            (None, None) => {}
        }

        Ok(())
    }
}

/// `names` in `languages` only, as a JSON object by language code; `None` when none are left.
pub(crate) fn recorded(names: BTreeMap<String, String>, languages: &[String]) -> Option<serde_json::Value> {
    let kept: serde_json::Map<String, serde_json::Value> = names
        .into_iter()
        .filter(|(code, _)| languages.contains(code))
        .map(|(code, name)| (code, serde_json::Value::String(name)))
        .collect();

    (!kept.is_empty()).then_some(serde_json::Value::Object(kept))
}
