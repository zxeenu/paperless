use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::Tenant;

/// Every setting an organization may choose a value for. Like [`crate::models::PermissionName`],
/// the list lives here; organizations only store values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub enum ConfigKey {
    #[serde(rename = "login.welcome_message")]
    LoginWelcomeMessage,
    #[serde(rename = "navigation.show_folders")]
    ShowFolders,
    #[serde(rename = "documents.per_page")]
    DocumentsPerPage,
    #[serde(rename = "login.hide_from_sign_in_emails")]
    HideFromSignInEmails,
}

/// What kind of value a setting holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfigType {
    String,
    Bool,
    Number,
    Object,
}

const MAX_STRING_LENGTH: usize = 1000;

impl ConfigType {
    /// Why `value` can't be stored as this type, if it can't.
    pub fn check(self, value: &Value) -> Result<(), &'static str> {
        match (self, value) {
            (ConfigType::String, Value::String(text)) if text.chars().count() > MAX_STRING_LENGTH => {
                Err("Must be 1000 characters or fewer.")
            }
            (ConfigType::String, Value::String(_))
            | (ConfigType::Bool, Value::Bool(_))
            | (ConfigType::Number, Value::Number(_))
            | (ConfigType::Object, Value::Object(_)) => Ok(()),
            (ConfigType::String, _) => Err("Must be text."),
            (ConfigType::Bool, _) => Err("Must be true or false."),
            (ConfigType::Number, _) => Err("Must be a number."),
            (ConfigType::Object, _) => Err("Must be a JSON object, such as {\"name\": \"value\"}."),
        }
    }
}

/// A list of settings defined in code, whose values are stored as JSON by name. Implemented by
/// [`ConfigKey`] for organizations and `PlatformConfigKey` for the whole platform.
pub trait ConfigKeyDefinition: Copy + 'static {
    const ALL: &'static [Self];

    /// The name values are stored and routed under, such as `login.welcome_message`.
    fn name(self) -> &'static str;
    fn label(self) -> &'static str;
    fn description(self) -> &'static str;
    fn value_type(self) -> ConfigType;
    fn default_value(self) -> Value;

    /// Why `value` can't be stored for this key, if it can't. Keys may add rules to their type's.
    fn check(self, value: &Value) -> Result<(), &'static str> {
        self.value_type().check(value)
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|key| key.name() == name)
    }

    /// The stored value if it's still valid for the key, otherwise the default.
    fn resolve(self, stored: Option<Value>) -> Value {
        stored
            .filter(|value| self.check(value).is_ok())
            .unwrap_or_else(|| self.default_value())
    }
}

/// A setting as settings pages show it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ConfigItem {
    /// The setting's name, such as `login.welcome_message`, as the update routes take it.
    pub key: String,
    pub label: String,
    pub description: String,
    pub r#type: ConfigType,
    pub value: Value,
    pub default: Value,
    /// Whether a value was chosen, rather than the default used.
    pub is_set: bool,
}

/// Every key of `K`, with its value from `stored` (name and value pairs) or its default.
pub fn config_items<K: ConfigKeyDefinition>(stored: &[(String, Value)]) -> Vec<ConfigItem> {
    K::ALL
        .iter()
        .map(|&key| {
            let value = stored
                .iter()
                .find(|(name, _)| name == key.name())
                .map(|(_, value)| value.clone())
                .filter(|value| key.check(value).is_ok());

            ConfigItem {
                key: key.name().to_string(),
                label: key.label().to_string(),
                description: key.description().to_string(),
                r#type: key.value_type(),
                is_set: value.is_some(),
                value: key.resolve(value),
                default: key.default_value(),
            }
        })
        .collect()
}

impl ConfigKeyDefinition for ConfigKey {
    const ALL: &'static [Self] = &[
        ConfigKey::LoginWelcomeMessage,
        ConfigKey::ShowFolders,
        ConfigKey::DocumentsPerPage,
        ConfigKey::HideFromSignInEmails,
    ];

    fn name(self) -> &'static str {
        match self {
            ConfigKey::LoginWelcomeMessage => "login.welcome_message",
            ConfigKey::ShowFolders => "navigation.show_folders",
            ConfigKey::DocumentsPerPage => "documents.per_page",
            ConfigKey::HideFromSignInEmails => "login.hide_from_sign_in_emails",
        }
    }

    fn value_type(self) -> ConfigType {
        match self {
            ConfigKey::LoginWelcomeMessage => ConfigType::String,
            ConfigKey::ShowFolders => ConfigType::Bool,
            ConfigKey::DocumentsPerPage => ConfigType::Number,
            ConfigKey::HideFromSignInEmails => ConfigType::Bool,
        }
    }

    fn default_value(self) -> Value {
        match self {
            ConfigKey::LoginWelcomeMessage => json!(""),
            ConfigKey::ShowFolders => json!(true),
            ConfigKey::DocumentsPerPage => json!(25),
            ConfigKey::HideFromSignInEmails => json!(false),
        }
    }

    fn label(self) -> &'static str {
        match self {
            ConfigKey::LoginWelcomeMessage => "Sign-in welcome message",
            ConfigKey::ShowFolders => "Show Folders",
            ConfigKey::DocumentsPerPage => "Documents per page",
            ConfigKey::HideFromSignInEmails => "Leave out of sign-in emails",
        }
    }

    fn description(self) -> &'static str {
        match self {
            ConfigKey::LoginWelcomeMessage => {
                "Shown under the title on the sign-in page. Leave empty for the usual text."
            }
            ConfigKey::ShowFolders => "Whether the sidebar offers the Folders page.",
            ConfigKey::DocumentsPerPage => "How many documents the document lists show at once, from 5 to 100.",
            ConfigKey::HideFromSignInEmails => {
                "People who don't know where to sign in can ask the platform to email them a link to each of their organizations' sign-in pages. Turn this on to leave this organization out, so its address is never sent that way. Members can still sign in at its own address."
            }
        }
    }
}

/// An organization's value for one [`ConfigKey`].
#[tenant_owned]
#[model]
pub struct DynamicTenantConfig {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    /// A [`ConfigKey::name`]. Kept as text so a key removed from the code doesn't break loading.
    pub key: String,
    pub value: Value,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

impl DynamicTenantConfig {
    /// The organization's value for `key`, or its default. A stored value of the wrong type, such
    /// as one saved before the key's type changed, counts as unset.
    pub async fn current(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<Value> {
        let stored = DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant_id) & DynamicTenantConfig::key.eq(key.name()))
            .first()
            .await?;

        Ok(key.resolve(stored.map(|config| config.value)))
    }

    pub async fn text(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<String> {
        Ok(Self::current(tenant_id, key)
            .await?
            .as_str()
            .unwrap_or_default()
            .to_string())
    }

    pub async fn flag(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<bool> {
        Ok(Self::current(tenant_id, key).await?.as_bool().unwrap_or_default())
    }

    pub async fn number(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<f64> {
        Ok(Self::current(tenant_id, key).await?.as_f64().unwrap_or_default())
    }

    /// How many documents the organization's lists show at once, kept between 5 and 100.
    pub async fn documents_per_page(tenant_id: uuid::Uuid) -> laravel::Result<u64> {
        Ok(Self::number(tenant_id, ConfigKey::DocumentsPerPage)
            .await?
            .round()
            .clamp(5.0, 100.0) as u64)
    }

    /// Every key the organization has stored a value for.
    pub async fn stored(tenant_id: uuid::Uuid) -> laravel::Result<Vec<DynamicTenantConfig>> {
        DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant_id))
            .get()
            .await
    }

    /// Stores `value` for `key`, which the caller has checked with [`ConfigKeyDefinition::check`].
    pub async fn set(
        tenant_id: uuid::Uuid,
        key: ConfigKey,
        value: Value,
        by_user_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        let existing = DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant_id) & DynamicTenantConfig::key.eq(key.name()))
            .first()
            .await?;

        match existing {
            Some(mut config) => {
                config
                    .update()
                    .value(value)
                    .updated_by_user_id(Some(by_user_id))
                    .await?;
            }
            None => {
                create!(DynamicTenantConfig {
                    tenant_id: tenant_id,
                    key: key.name(),
                    value: value,
                    updated_by_user_id: Some(by_user_id),
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Goes back to the key's default.
    pub async fn reset(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<()> {
        DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant_id) & DynamicTenantConfig::key.eq(key.name()))
            .delete()
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_must_match_their_type() {
        assert!(ConfigType::String.check(&json!("hello")).is_ok());
        assert!(ConfigType::String.check(&json!(1)).is_err());
        assert!(ConfigType::String.check(&json!("x".repeat(1001))).is_err());
        assert!(ConfigType::Bool.check(&json!(false)).is_ok());
        assert!(ConfigType::Bool.check(&json!("true")).is_err());
        assert!(ConfigType::Number.check(&json!(2.5)).is_ok());
        assert!(ConfigType::Number.check(&json!("2")).is_err());
        assert!(
            ConfigType::Object
                .check(&json!({ "primary": "teal", "radius": 4 }))
                .is_ok()
        );
        assert!(ConfigType::Object.check(&json!([1, 2])).is_err());
        assert!(ConfigType::Object.check(&Value::Null).is_err());
    }

    #[test]
    fn every_default_has_its_keys_type() {
        for &key in ConfigKey::ALL {
            assert!(key.check(&key.default_value()).is_ok(), "{key:?}");
            assert_eq!(ConfigKey::from_name(key.name()), Some(key));
        }
    }
}
