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
    #[serde(rename = "demo_url")]
    DemoUrl,
    #[serde(rename = "sign_in_prefill_email")]
    SignInPrefillEmail,
    #[serde(rename = "sign_in_prefill_password")]
    SignInPrefillPassword,
    #[serde(rename = "telegram_server_name")]
    TelegramServerName,
    #[serde(rename = "two_factor_exempt_emails")]
    TwoFactorExemptEmails,
    #[serde(rename = "banner")]
    Banner,
    #[serde(rename = "bank_details")]
    BankDetails,
    #[serde(rename = "charge_tax")]
    ChargeTax,
}

/// The longest banner, in characters: one line on a wide screen.
const MAX_BANNER_CHARACTERS: usize = 300;

/// The most a platform admin can allow a PDF to be, in MB.
const MAX_PDF_UPLOAD_MB_CEILING: u64 = 1024;

impl ConfigKeyDefinition for PlatformConfigKey {
    const ALL: &'static [Self] = &[
        PlatformConfigKey::ContactEmailAddress,
        PlatformConfigKey::MaxPdfUploadMb,
        PlatformConfigKey::DemoUrl,
        PlatformConfigKey::SignInPrefillEmail,
        PlatformConfigKey::SignInPrefillPassword,
        PlatformConfigKey::TelegramServerName,
        PlatformConfigKey::TwoFactorExemptEmails,
        PlatformConfigKey::Banner,
        PlatformConfigKey::BankDetails,
        PlatformConfigKey::ChargeTax,
    ];

    fn name(self) -> &'static str {
        match self {
            PlatformConfigKey::ContactEmailAddress => "contact_email_address",
            PlatformConfigKey::MaxPdfUploadMb => "max_pdf_upload_mb",
            PlatformConfigKey::DemoUrl => "demo_url",
            PlatformConfigKey::SignInPrefillEmail => "sign_in_prefill_email",
            PlatformConfigKey::SignInPrefillPassword => "sign_in_prefill_password",
            PlatformConfigKey::TelegramServerName => "telegram_server_name",
            PlatformConfigKey::TwoFactorExemptEmails => "two_factor_exempt_emails",
            PlatformConfigKey::Banner => "banner",
            PlatformConfigKey::BankDetails => "bank_details",
            PlatformConfigKey::ChargeTax => "charge_tax",
        }
    }

    fn label(self) -> &'static str {
        match self {
            PlatformConfigKey::ContactEmailAddress => "Contact email address",
            PlatformConfigKey::MaxPdfUploadMb => "Largest PDF upload (MB)",
            PlatformConfigKey::DemoUrl => "Demo link",
            PlatformConfigKey::SignInPrefillEmail => "Prefilled sign-in email",
            PlatformConfigKey::SignInPrefillPassword => "Prefilled sign-in password",
            PlatformConfigKey::TelegramServerName => "Server name in Telegram",
            PlatformConfigKey::TwoFactorExemptEmails => "Accounts exempt from two-factor sign-in",
            PlatformConfigKey::Banner => "Banner",
            PlatformConfigKey::BankDetails => "Bank transfer details",
            PlatformConfigKey::ChargeTax => "Charge tax",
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
            PlatformConfigKey::DemoUrl => {
                "Where the landing page's “Try the demo” buttons lead, such as https://demo.example.com/login. Leave empty for this app's own sign-in page."
            }
            PlatformConfigKey::SignInPrefillEmail => {
                "Filled in on the platform domain's sign-in page while the “Prefilled sign-in” feature is on, for staging or a demo. Shown to anyone who opens the page: on a server, use a throwaway account, never a platform admin."
            }
            PlatformConfigKey::SignInPrefillPassword => {
                "The password filled in with the prefilled email. Anyone who opens the platform's sign-in page can read it while the feature is on."
            }
            PlatformConfigKey::TelegramServerName => {
                "How Telegram messages name this server while the “Server name in Telegram” feature is on, such as “staging”. Leave empty to use the platform domain."
            }
            PlatformConfigKey::TwoFactorExemptEmails => {
                "Email addresses, separated by commas, that never have to set up two-factor sign-in and can't: shared accounts, such as a demo account whose password is shown to anyone. Everyone listed signs in with their password alone, whatever their role, so list only accounts that guard nothing real."
            }
            PlatformConfigKey::ChargeTax => {
                "Whether charges carry tax, at the rate for each organization's region and tax category (Platform → Taxes). On by default; turn it off where the platform isn't registered for tax. Prices are before tax."
            }
            PlatformConfigKey::BankDetails => {
                "How organizations pay by bank transfer, shown on their Plan page when payment is asked for: the bank, the account's name and number, and what reference to give. They then upload the transfer slip for review. Up to 1000 characters, shown as written."
            }
            PlatformConfigKey::Banner => {
                "A message shown across the top of every page but the landing page, to everyone, signed in or not and in every organization, such as “This is the demo environment: don't enter real data.” Up to 300 characters, shown as written. Leave empty to show none."
            }
        }
    }

    fn value_type(self) -> ConfigType {
        match self {
            PlatformConfigKey::ContactEmailAddress => ConfigType::String,
            PlatformConfigKey::MaxPdfUploadMb => ConfigType::Number,
            PlatformConfigKey::DemoUrl
            | PlatformConfigKey::SignInPrefillEmail
            | PlatformConfigKey::SignInPrefillPassword
            | PlatformConfigKey::TelegramServerName
            | PlatformConfigKey::TwoFactorExemptEmails
            | PlatformConfigKey::Banner => ConfigType::String,
            PlatformConfigKey::BankDetails => ConfigType::Text,
            PlatformConfigKey::ChargeTax => ConfigType::Bool,
        }
    }

    fn default_value(self) -> Value {
        match self {
            PlatformConfigKey::ChargeTax => json!(true),
            PlatformConfigKey::ContactEmailAddress => json!(""),
            PlatformConfigKey::MaxPdfUploadMb => json!(25),
            PlatformConfigKey::DemoUrl
            | PlatformConfigKey::SignInPrefillEmail
            | PlatformConfigKey::SignInPrefillPassword
            | PlatformConfigKey::TelegramServerName
            | PlatformConfigKey::TwoFactorExemptEmails
            | PlatformConfigKey::Banner
            | PlatformConfigKey::BankDetails => json!(""),
        }
    }

    fn check(self, value: &Value) -> Result<(), &'static str> {
        self.value_type().check(value)?;

        match self {
            PlatformConfigKey::ChargeTax => match value {
                Value::Bool(_) => Ok(()),
                _ => Err("Must be on or off."),
            },
            PlatformConfigKey::ContactEmailAddress | PlatformConfigKey::SignInPrefillEmail => match value.as_str() {
                Some(email) if !email.is_empty() && !looks_like_email(email) => Err("Must be an email address."),
                _ => Ok(()),
            },
            PlatformConfigKey::MaxPdfUploadMb => match value.as_u64() {
                Some(1..=MAX_PDF_UPLOAD_MB_CEILING) => Ok(()),
                _ => Err("Must be a whole number from 1 to 1024."),
            },
            PlatformConfigKey::DemoUrl => match value.as_str() {
                Some(url) if !url.is_empty() && !looks_like_web_address(url) => {
                    Err("Must be a web address starting with https:// or http://.")
                }
                _ => Ok(()),
            },
            PlatformConfigKey::TwoFactorExemptEmails => match value.as_str() {
                Some(list) if !email_list(list).all(|email| looks_like_email(&email)) => {
                    Err("Must be email addresses, separated by commas.")
                }
                _ => Ok(()),
            },
            PlatformConfigKey::Banner => match value.as_str() {
                Some(text) if text.chars().count() > MAX_BANNER_CHARACTERS => Err("Must be 300 characters or fewer."),
                _ => Ok(()),
            },
            PlatformConfigKey::SignInPrefillPassword
            | PlatformConfigKey::TelegramServerName
            | PlatformConfigKey::BankDetails => Ok(()),
        }
    }
}

/// The addresses in a list separated by commas, spaces or new lines, lowercased.
fn email_list(list: &str) -> impl Iterator<Item = String> + '_ {
    list.split([',', ';', ' ', '\n', '\r', '\t'])
        .filter(|email| !email.is_empty())
        .map(str::to_lowercase)
}

/// An `http` or `https` address with a host and no spaces: enough to catch typos.
fn looks_like_web_address(text: &str) -> bool {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));

    rest.is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        !host.is_empty() && !text.chars().any(char::is_whitespace)
    })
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

    /// Whether charges carry tax.
    pub async fn charges_tax() -> laravel::Result<bool> {
        Ok(Self::current(PlatformConfigKey::ChargeTax)
            .await?
            .as_bool()
            .unwrap_or(true))
    }

    /// Where people can ask for help, if platform admins set it.
    pub async fn contact_email() -> laravel::Result<Option<String>> {
        Self::text(PlatformConfigKey::ContactEmailAddress).await
    }

    /// The largest PDF anyone can upload, in bytes.
    pub async fn max_pdf_upload_bytes() -> laravel::Result<i64> {
        let megabytes = Self::current(PlatformConfigKey::MaxPdfUploadMb)
            .await?
            .as_i64()
            .unwrap_or(25);

        Ok(megabytes * 1024 * 1024)
    }

    /// Where the landing page's demo buttons lead: the platform's choice, or this app's sign-in
    /// page. Not the bare `APP_URL`, since that's the landing page again for guests.
    pub async fn demo_url() -> laravel::Result<String> {
        if let Some(chosen) = Self::text(PlatformConfigKey::DemoUrl).await? {
            return Ok(chosen);
        }

        let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
        Ok(format!(
            "{app_url}{}",
            crate::http::handlers::public::login_page::path()
        ))
    }

    /// Whether `email` is in `two_factor_exempt_emails`.
    pub async fn exempt_from_two_factor(email: &str) -> laravel::Result<bool> {
        let list = Self::text(PlatformConfigKey::TwoFactorExemptEmails)
            .await?
            .unwrap_or_default();
        let email = email.to_lowercase();

        Ok(email_list(&list).any(|listed| listed == email))
    }

    /// The platform's value for a text setting, trimmed, or `None` when it's empty.
    pub async fn text(key: PlatformConfigKey) -> laravel::Result<Option<String>> {
        Ok(Self::current(key)
            .await?
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string))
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
    /// `by_user_id` is `None` from the console.
    pub async fn set(
        key: PlatformConfigKey,
        value: Value,
        by_user_id: impl Into<Option<uuid::Uuid>>,
    ) -> laravel::Result<()> {
        DynamicPlatformConfig::update_or_create(
            DynamicPlatformConfig::key.eq(key.name()),
            create!(DynamicPlatformConfig {
                value: value,
                updated_by_user_id: by_user_id.into(),
                ..
            }),
        )
        .await?;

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
    fn the_banner_is_at_most_300_characters() {
        let key = PlatformConfigKey::Banner;

        assert!(key.check(&json!("")).is_ok());
        assert!(key.check(&json!("ސ".repeat(300))).is_ok());
        assert!(key.check(&json!("a".repeat(301))).is_err());
    }

    #[test]
    fn the_demo_link_must_be_empty_or_a_web_address() {
        let key = PlatformConfigKey::DemoUrl;

        assert!(key.check(&json!("")).is_ok());
        assert!(key.check(&json!("https://demo.paperless.example/login")).is_ok());
        assert!(key.check(&json!("http://localhost:8000")).is_ok());
        assert!(key.check(&json!("demo.paperless.example")).is_err());
        assert!(key.check(&json!("https://")).is_err());
        assert!(key.check(&json!("https://demo .example")).is_err());
        assert!(key.check(&json!("javascript:alert(1)")).is_err());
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
