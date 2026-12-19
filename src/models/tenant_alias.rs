use std::collections::BTreeMap;

use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{DynamicTenantConfig, Language, Tenant};

/// The organization's name written in another language it uses, one per language.
#[tenant_owned]
#[model]
pub struct TenantAlias {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    /// A `languages.code`.
    pub language_code: String,
    pub name: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

impl TenantAlias {
    /// The organization's names by language code, in every language one was written in.
    pub async fn of(tenant_id: uuid::Uuid) -> laravel::Result<BTreeMap<String, String>> {
        Ok(TenantAlias::scoped(tenant_id)
            .get()
            .await?
            .into_iter()
            .map(|alias| (alias.language_code, alias.name))
            .collect())
    }

    /// Refuses (`409`) while the organization has no name in a language besides English its audit
    /// trails are written in, since every signed copy names the organization.
    pub async fn ensure_named_for_audit_trail(tenant_id: uuid::Uuid) -> laravel::Result<()> {
        let names = TenantAlias::of(tenant_id).await?;
        let missing: Vec<Language> = Language::of_audit_trail(tenant_id)
            .await?
            .into_iter()
            .filter(|language| !names.contains_key(&language.code))
            .collect();

        if !missing.is_empty() {
            laravel::abort!(
                laravel::http::StatusCode::CONFLICT,
                "The organization's name in {} is needed first, since signed copies record it: someone who manages the organization can add it on the Organization page.",
                Language::names(&missing)
            );
        }

        Ok(())
    }

    /// The organization's names in the languages it uses now, by language code, as a history
    /// record keeps them (`{"dv": "…"}`); `None` when there are none.
    pub async fn recorded(tenant_id: uuid::Uuid) -> laravel::Result<Option<serde_json::Value>> {
        let names = TenantAlias::of(tenant_id).await?;
        Ok(super::user_alias::recorded(
            names,
            &DynamicTenantConfig::extra_languages(tenant_id).await?,
        ))
    }

    /// Sets the organization's name in `code`, or with `None` removes it.
    pub async fn set(tenant_id: uuid::Uuid, code: &str, name: Option<&str>) -> laravel::Result<()> {
        let existing = TenantAlias::scoped(tenant_id)
            .filter(TenantAlias::language_code.eq(code))
            .first()
            .await?;

        match (existing, name) {
            (Some(mut alias), Some(name)) => {
                alias.update().name(name.to_string()).await?;
            }
            (Some(alias), None) => {
                TenantAlias::scoped(tenant_id)
                    .filter(TenantAlias::id.eq(alias.id))
                    .delete()
                    .await?;
            }
            (None, Some(name)) => {
                create!(TenantAlias {
                    tenant_id: tenant_id,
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
