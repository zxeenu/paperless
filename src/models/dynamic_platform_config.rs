use laravel::db::sqlx::types::uuid;
use laravel::model::{create, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::{ConfigKeyDefinition, ConfigType};

/// Every platform-wide setting. Platform admins choose the values; the list lives here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PlatformConfigKey {
    #[serde(rename = "contact_email_address")]
    ContactEmailAddress,
    #[serde(rename = "max_pdf_upload_mb")]
    MaxPdfUploadMb,
}

/// The most a platform admin can allow a PDF to be, in MB.
const MAX_PDF_UPLOAD_MB_CEILING: u64 = 1024;

impl ConfigKeyDefinition for PlatformConfigKey {
    const ALL: &'static [Self] = &[
        PlatformConfigKey::ContactEmailAddress,
        PlatformConfigKey::MaxPdfUploadMb,
    ];

    fn name(self) -> &'static str {
        match self {
            PlatformConfigKey::ContactEmailAddress => "contact_email_address",
            PlatformConfigKey::MaxPdfUploadMb => "max_pdf_upload_mb",
        }
    }

    fn label(self) -> &'static str {
        match self {
            PlatformConfigKey::ContactEmailAddress => "Contact email address",
            PlatformConfigKey::MaxPdfUploadMb => "Largest PDF upload (MB)",
        }
    }

    fn description(self) -> &'static str {
        match self {
            PlatformConfigKey::ContactEmailAddress => {
                "Where people can ask for help, shown on every sign-in page. Leave empty to show none."
            }
            PlatformConfigKey::MaxPdfUploadMb => {
                "The largest PDF anyone can upload, in megabytes: a whole number from 1 to 1024."
            }
        }
    }

    fn value_type(self) -> ConfigType {
        match self {
            PlatformConfigKey::ContactEmailAddress => ConfigType::String,
            PlatformConfigKey::MaxPdfUploadMb => ConfigType::Number,
        }
    }

    fn default_value(self) -> Value {
        match self {
            PlatformConfigKey::ContactEmailAddress => json!(""),
            PlatformConfigKey::MaxPdfUploadMb => json!(25),
        }
    }

    fn check(self, value: &Value) -> Result<(), &'static str> {
        self.value_type().check(value)?;

        match self {
            PlatformConfigKey::ContactEmailAddress => match value.as_str() {
                Some(email) if !email.is_empty() && !looks_like_email(email) => Err("Must be an email address."),
                _ => Ok(()),
            },
            PlatformConfigKey::MaxPdfUploadMb => match value.as_u64() {
                Some(1..=MAX_PDF_UPLOAD_MB_CEILING) => Ok(()),
                _ => Err("Must be a whole number from 1 to 1024."),
            },
        }
    }
}

/// One `@` between a local part and a domain with a dot, and no spaces: enough to catch typos.
fn looks_like_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };

    !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !text.chars().any(char::is_whitespace)
}

/// The platform's value for one [`PlatformConfigKey`].
#[model]
pub struct DynamicPlatformConfig {
    pub id: uuid::Uuid,
    /// A [`PlatformConfigKey`] name. Kept as text so a key removed from the code doesn't break loading.
    pub key: String,
    pub value: Value,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DynamicPlatformConfig {
    /// The platform's value for `key`, or its default.
    pub async fn current(key: PlatformConfigKey) -> laravel::Result<Value> {
        let stored = DynamicPlatformConfig::query()
            .filter(DynamicPlatformConfig::key.eq(key.name()))
            .first()
            .await?;

        Ok(key.resolve(stored.map(|config| config.value)))
    }

    /// Where people can ask for help, if platform admins set it.
    pub async fn contact_email() -> laravel::Result<Option<String>> {
        Ok(Self::current(PlatformConfigKey::ContactEmailAddress)
            .await?
            .as_str()
            .map(str::trim)
            .filter(|email| !email.is_empty())
            .map(str::to_string))
    }

    /// The largest PDF anyone can upload, in bytes.
    pub async fn max_pdf_upload_bytes() -> laravel::Result<i64> {
        let megabytes = Self::current(PlatformConfigKey::MaxPdfUploadMb)
            .await?
            .as_i64()
            .unwrap_or(25);

        Ok(megabytes * 1024 * 1024)
    }

    /// Every key with a stored value, as name and value pairs.
    pub async fn stored() -> laravel::Result<Vec<(String, Value)>> {
        Ok(DynamicPlatformConfig::query()
            .get()
            .await?
            .into_iter()
            .map(|config| (config.key, config.value))
            .collect())
    }

    /// Stores `value` for `key`, which the caller has checked with [`ConfigKeyDefinition::check`].
    pub async fn set(key: PlatformConfigKey, value: Value, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        match DynamicPlatformConfig::query()
            .filter(DynamicPlatformConfig::key.eq(key.name()))
            .first()
            .await?
        {
            Some(mut config) => {
                config
                    .update()
                    .value(value)
                    .updated_by_user_id(Some(by_user_id))
                    .await?;
            }
            None => {
                create!(DynamicPlatformConfig {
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
    pub async fn reset(key: PlatformConfigKey) -> laravel::Result<()> {
        DynamicPlatformConfig::query()
            .filter(DynamicPlatformConfig::key.eq(key.name()))
            .delete()
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contact_email_must_be_empty_or_an_email_address() {
        let key = PlatformConfigKey::ContactEmailAddress;

        assert!(key.check(&json!("")).is_ok());
        assert!(key.check(&json!("help@paperless.example")).is_ok());
        assert!(key.check(&json!("help")).is_err());
        assert!(key.check(&json!("help@localhost")).is_err());
        assert!(key.check(&json!("help me@paperless.example")).is_err());
        assert!(key.check(&json!(true)).is_err());
    }

    #[test]
    fn the_largest_pdf_upload_is_a_whole_number_of_megabytes() {
        let key = PlatformConfigKey::MaxPdfUploadMb;

        assert!(key.check(&json!(1)).is_ok());
        assert!(key.check(&json!(1024)).is_ok());
        assert!(key.check(&json!(0)).is_err());
        assert!(key.check(&json!(1025)).is_err());
        assert!(key.check(&json!(2.5)).is_err());
        assert!(key.check(&json!(-3)).is_err());
        assert!(key.check(&json!("25")).is_err());
    }
}
