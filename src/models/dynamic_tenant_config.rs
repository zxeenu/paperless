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
    #[serde(rename = "security.require_two_factor")]
    RequireTwoFactor,
    #[serde(rename = "security.confirm_identity_when_signing")]
    ConfirmIdentityWhenSigning,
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
        ConfigKey::RequireTwoFactor,
        ConfigKey::ConfirmIdentityWhenSigning,
    ];

    fn name(self) -> &'static str {
        match self {
            ConfigKey::LoginWelcomeMessage => "login.welcome_message",
            ConfigKey::ShowFolders => "navigation.show_folders",
            ConfigKey::DocumentsPerPage => "documents.per_page",
            ConfigKey::HideFromSignInEmails => "login.hide_from_sign_in_emails",
            ConfigKey::RequireTwoFactor => "security.require_two_factor",
            ConfigKey::ConfirmIdentityWhenSigning => "security.confirm_identity_when_signing",
        }
    }

    fn value_type(self) -> ConfigType {
        match self {
            ConfigKey::LoginWelcomeMessage => ConfigType::String,
            ConfigKey::ShowFolders => ConfigType::Bool,
            ConfigKey::DocumentsPerPage => ConfigType::Number,
            ConfigKey::HideFromSignInEmails => ConfigType::Bool,
            ConfigKey::RequireTwoFactor => ConfigType::Bool,
            ConfigKey::ConfirmIdentityWhenSigning => ConfigType::Bool,
        }
    }

    fn default_value(self) -> Value {
        match self {
            ConfigKey::LoginWelcomeMessage => json!(""),
            ConfigKey::ShowFolders => json!(true),
            ConfigKey::DocumentsPerPage => json!(25),
            ConfigKey::HideFromSignInEmails => json!(false),
            ConfigKey::RequireTwoFactor => json!(false),
            ConfigKey::ConfirmIdentityWhenSigning => json!(true),
        }
    }

    fn label(self) -> &'static str {
        match self {
            ConfigKey::LoginWelcomeMessage => "Sign-in welcome message",
            ConfigKey::ShowFolders => "Show Folders",
            ConfigKey::DocumentsPerPage => "Documents per page",
            ConfigKey::HideFromSignInEmails => "Leave out of sign-in emails",
            ConfigKey::RequireTwoFactor => "Require two-factor sign-in for everyone",
            ConfigKey::ConfirmIdentityWhenSigning => "Confirm identity when signing",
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
            ConfigKey::RequireTwoFactor => {
                "Members who can manage people, roles, access or the organization, or cancel workflows, always need a code from an authenticator app to sign in. Turn this on to require it of every member: anyone without it is asked to set it up before they can carry on."
            }
            ConfigKey::ConfirmIdentityWhenSigning => {
                "Approving or rejecting a document asks for a code from the signatory's authenticator app, or their password if they don't use one, unless they confirmed in the last five minutes. Each decision records whether it was confirmed and how, so a signature shows the signatory was there, not only that their session was open."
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
    /// The value of `key` that applies to the organization, from whichever level decided it.
    pub async fn current(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<Value> {
        Ok(Self::resolved(tenant_id, key).await?.value)
    }

    /// The value of `key` that applies to the organization, which level decided it, and whether
    /// the organization may change it.
    pub async fn resolved(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<ResolvedConfig> {
        let platform = PlatformConfigRule::query()
            .filter(PlatformConfigRule::key.eq(key.name()))
            .first()
            .await?;
        let for_organization = TenantConfigRule::query()
            .filter(TenantConfigRule::tenant_id.eq(tenant_id) & TenantConfigRule::key.eq(key.name()))
            .first()
            .await?;
        let own = DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant_id) & DynamicTenantConfig::key.eq(key.name()))
            .first()
            .await?;

        Ok(resolve_config(
            key,
            platform.map(PlatformConfigRule::rule),
            for_organization.map(TenantConfigRule::rule),
            own.map(|config| config.value),
        ))
    }

    /// [`resolved`](Self::resolved) for one organization, from rows already loaded: the
    /// platform's rules, and any number of organizations' rules and own values (only
    /// `tenant_id`'s count).
    pub fn resolved_from(
        tenant_id: uuid::Uuid,
        key: ConfigKey,
        platform: &[PlatformConfigRule],
        for_organizations: &[TenantConfigRule],
        own: &[DynamicTenantConfig],
    ) -> ResolvedConfig {
        resolve_config(
            key,
            platform
                .iter()
                .find(|rule| rule.key == key.name())
                .cloned()
                .map(PlatformConfigRule::rule),
            for_organizations
                .iter()
                .find(|rule| rule.tenant_id == tenant_id && rule.key == key.name())
                .cloned()
                .map(TenantConfigRule::rule),
            own.iter()
                .find(|config| config.tenant_id == tenant_id && config.key == key.name())
                .map(|config| config.value.clone()),
        )
    }

    /// The platform's rule for `key` in one organization, from rules already loaded.
    pub fn rule_for(
        tenant_id: uuid::Uuid,
        key: ConfigKey,
        for_organizations: &[TenantConfigRule],
    ) -> Option<RuleSetting> {
        rule_setting(
            key,
            tenant_settings(for_organizations)
                .zip(for_organizations)
                .filter_map(|(setting, rule)| (rule.tenant_id == tenant_id).then_some(setting)),
        )
    }

    /// Every setting the organization's settings page shows: all but those the platform hid.
    pub async fn items(tenant_id: uuid::Uuid) -> laravel::Result<Vec<TenantConfigItem>> {
        let mut items = Vec::new();
        for &key in ConfigKey::ALL {
            let resolved = Self::resolved(tenant_id, key).await?;
            if resolved.hidden {
                continue;
            }
            items.push(TenantConfigItem {
                key: key.name().to_string(),
                label: key.label().to_string(),
                description: key.description().to_string(),
                r#type: key.value_type(),
                value: resolved.value,
                default: key.default_value(),
                decided_by: resolved.decided_by,
                organization_may_change: resolved.organization_may_change,
            });
        }

        Ok(items)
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

/// Which level decided the value of an organization setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfigLevel {
    /// Nobody chose: the setting's default.
    Default,
    /// The platform, for every organization.
    Platform,
    /// The platform, for this organization alone.
    PlatformForOrganization,
    Organization,
}

/// A platform rule: the value it sets, whether the level below may change it, and whether the
/// organization sees the setting at all.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigRule {
    pub value: Value,
    pub overridable: bool,
    pub hidden: bool,
}

/// The value that applies, which level decided it, whether the organization may change it, and
/// whether it sees the setting at all.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct ResolvedConfig {
    pub value: Value,
    pub decided_by: ConfigLevel,
    pub organization_may_change: bool,
    /// Left out of the organization's settings by the platform; never changeable then.
    pub hidden: bool,
}

/// The platform's rule for this organization if it set one, otherwise its rule for every
/// organization, decides unless it lets the organization change the setting; then the
/// organization's own choice wins, if it made one. Both platform rules are the platform's own
/// choices, so the one for this organization replaces the one for all, locked or not. A value of
/// the wrong type for the key, such as one saved before its type changed, counts as not chosen.
/// An organization's choice under a locked rule is kept, just ignored, so it applies again once
/// the rule is unlocked. A hidden rule is locked too, whatever it says.
pub fn resolve_config(
    key: ConfigKey,
    platform: Option<ConfigRule>,
    for_organization: Option<ConfigRule>,
    organization: Option<Value>,
) -> ResolvedConfig {
    let valid = |rule: &ConfigRule| key.check(&rule.value).is_ok();
    let rule = match (for_organization.filter(valid), platform.filter(valid)) {
        (Some(rule), _) => Some((ConfigLevel::PlatformForOrganization, rule)),
        (None, Some(rule)) => Some((ConfigLevel::Platform, rule)),
        (None, None) => None,
    };

    let mut resolved = match rule {
        Some((level, rule)) => ResolvedConfig {
            value: rule.value,
            decided_by: level,
            organization_may_change: rule.overridable && !rule.hidden,
            hidden: rule.hidden,
        },
        None => ResolvedConfig {
            value: key.default_value(),
            decided_by: ConfigLevel::Default,
            organization_may_change: true,
            hidden: false,
        },
    };

    if resolved.organization_may_change
        && let Some(value) = organization.filter(|value| key.check(value).is_ok())
    {
        resolved.value = value;
        resolved.decided_by = ConfigLevel::Organization;
    }

    resolved
}

/// An organization setting as its settings page shows it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TenantConfigItem {
    pub key: String,
    pub label: String,
    pub description: String,
    pub r#type: ConfigType,
    /// The value that applies, from whichever level decided it.
    pub value: Value,
    pub default: Value,
    pub decided_by: ConfigLevel,
    /// Whether the organization may change it, or the platform has set it for them.
    pub organization_may_change: bool,
}

/// A value the platform sets, whether the organization may change it, and whether it sees the
/// setting at all.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct RuleSetting {
    pub value: Value,
    pub overridable: bool,
    pub hidden: bool,
}

impl RuleSetting {
    /// A value organizations may change.
    pub fn open(value: Value) -> Self {
        Self {
            value,
            overridable: true,
            hidden: false,
        }
    }

    /// A value organizations see and can't change.
    pub fn locked(value: Value) -> Self {
        Self {
            value,
            overridable: false,
            hidden: false,
        }
    }

    /// A value organizations neither see nor change.
    pub fn hidden(value: Value) -> Self {
        Self {
            value,
            overridable: false,
            hidden: true,
        }
    }

    fn rule(self) -> ConfigRule {
        ConfigRule {
            value: self.value,
            overridable: self.overridable && !self.hidden,
            hidden: self.hidden,
        }
    }
}

/// An organization setting as the platform's pages show it, with the platform's rule at one level.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ConfigRuleItem {
    pub key: String,
    pub label: String,
    pub description: String,
    pub r#type: ConfigType,
    pub default: Value,
    /// What applies where this level sets nothing: the default, or for one organization the
    /// platform's rule for every organization.
    pub inherited: RuleSetting,
    /// The rule set at this level, if any.
    pub rule: Option<RuleSetting>,
}

/// A stored rule's setting for `key`, if it has one that's still valid for the key's type.
fn rule_setting(key: ConfigKey, stored: impl IntoIterator<Item = (String, RuleSetting)>) -> Option<RuleSetting> {
    stored
        .into_iter()
        .find(|(name, setting)| name == key.name() && key.check(&setting.value).is_ok())
        .map(|(_, setting)| setting)
}

fn rule_item(key: ConfigKey, inherited: RuleSetting, rule: Option<RuleSetting>) -> ConfigRuleItem {
    ConfigRuleItem {
        key: key.name().to_string(),
        label: key.label().to_string(),
        description: key.description().to_string(),
        r#type: key.value_type(),
        default: key.default_value(),
        inherited,
        rule,
    }
}

fn default_setting(key: ConfigKey) -> RuleSetting {
    RuleSetting::open(key.default_value())
}

fn platform_settings(rules: &[PlatformConfigRule]) -> impl Iterator<Item = (String, RuleSetting)> + '_ {
    rules.iter().map(|rule| (rule.key.clone(), rule.setting()))
}

fn tenant_settings(rules: &[TenantConfigRule]) -> impl Iterator<Item = (String, RuleSetting)> + '_ {
    rules.iter().map(|rule| (rule.key.clone(), rule.setting()))
}

/// Every organization setting with the platform's rule for every organization.
pub fn platform_rule_items(rules: &[PlatformConfigRule]) -> Vec<ConfigRuleItem> {
    ConfigKey::ALL
        .iter()
        .map(|&key| rule_item(key, default_setting(key), rule_setting(key, platform_settings(rules))))
        .collect()
}

/// Every organization setting with the platform's rule for one organization (`for_tenant`, its
/// rows only), over its rule for every organization.
pub fn tenant_rule_items(platform: &[PlatformConfigRule], for_tenant: &[TenantConfigRule]) -> Vec<ConfigRuleItem> {
    ConfigKey::ALL
        .iter()
        .map(|&key| {
            let inherited = rule_setting(key, platform_settings(platform)).unwrap_or_else(|| default_setting(key));
            let rule = rule_setting(key, tenant_settings(for_tenant));

            rule_item(key, inherited, rule)
        })
        .collect()
}

/// The platform's value for one [`ConfigKey`] in every organization, and whether organizations may
/// change it.
#[model]
pub struct PlatformConfigRule {
    pub id: uuid::Uuid,
    /// A [`ConfigKey::name`].
    pub key: String,
    pub value: Value,
    pub overridable: bool,
    /// Left out of the organization's own settings; always locked.
    #[default]
    pub hidden: bool,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PlatformConfigRule {
    fn setting(&self) -> RuleSetting {
        RuleSetting {
            value: self.value.clone(),
            overridable: self.overridable,
            hidden: self.hidden,
        }
    }

    fn rule(self) -> ConfigRule {
        self.setting().rule()
    }

    /// Sets the rule for `key`; the caller has checked its value with [`ConfigKeyDefinition::check`].
    pub async fn set(key: ConfigKey, setting: RuleSetting, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        let RuleSetting {
            value,
            overridable,
            hidden,
        } = setting;
        let overridable = overridable && !hidden;
        match PlatformConfigRule::query()
            .filter(PlatformConfigRule::key.eq(key.name()))
            .first()
            .await?
        {
            Some(mut rule) => {
                rule.update()
                    .value(value)
                    .overridable(overridable)
                    .hidden(hidden)
                    .updated_by_user_id(Some(by_user_id))
                    .await?;
            }
            None => {
                create!(PlatformConfigRule {
                    key: key.name(),
                    value: value,
                    overridable: overridable,
                    hidden: hidden,
                    updated_by_user_id: Some(by_user_id),
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Takes the platform's rule for `key` away, so organizations choose again.
    pub async fn reset(key: ConfigKey) -> laravel::Result<()> {
        PlatformConfigRule::query()
            .filter(PlatformConfigRule::key.eq(key.name()))
            .delete()
            .await?;

        Ok(())
    }
}

/// The platform's value for one [`ConfigKey`] in one organization, overriding its rule for every
/// organization, and whether the organization may change it.
#[tenant_owned]
#[model]
pub struct TenantConfigRule {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    /// A [`ConfigKey::name`].
    pub key: String,
    pub value: Value,
    pub overridable: bool,
    /// Left out of the organization's own settings; always locked.
    #[default]
    pub hidden: bool,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

impl TenantConfigRule {
    fn setting(&self) -> RuleSetting {
        RuleSetting {
            value: self.value.clone(),
            overridable: self.overridable,
            hidden: self.hidden,
        }
    }

    fn rule(self) -> ConfigRule {
        self.setting().rule()
    }

    /// Sets the rule for `key` in the organization; the caller has checked its value.
    pub async fn set(
        tenant_id: uuid::Uuid,
        key: ConfigKey,
        setting: RuleSetting,
        by_user_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        let RuleSetting {
            value,
            overridable,
            hidden,
        } = setting;
        let overridable = overridable && !hidden;
        match TenantConfigRule::query()
            .filter(TenantConfigRule::tenant_id.eq(tenant_id) & TenantConfigRule::key.eq(key.name()))
            .first()
            .await?
        {
            Some(mut rule) => {
                rule.update()
                    .value(value)
                    .overridable(overridable)
                    .hidden(hidden)
                    .updated_by_user_id(Some(by_user_id))
                    .await?;
            }
            None => {
                create!(TenantConfigRule {
                    tenant_id: tenant_id,
                    key: key.name(),
                    value: value,
                    overridable: overridable,
                    hidden: hidden,
                    updated_by_user_id: Some(by_user_id),
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Takes the platform's rule for `key` in the organization away.
    pub async fn reset(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<()> {
        TenantConfigRule::query()
            .filter(TenantConfigRule::tenant_id.eq(tenant_id) & TenantConfigRule::key.eq(key.name()))
            .delete()
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(value: Value, overridable: bool) -> Option<ConfigRule> {
        Some(ConfigRule {
            value,
            overridable,
            hidden: false,
        })
    }

    #[test]
    fn the_lowest_level_allowed_to_choose_decides() {
        let key = ConfigKey::HideFromSignInEmails;

        let nobody = resolve_config(key, None, None, None);
        assert_eq!((nobody.value, nobody.decided_by), (json!(false), ConfigLevel::Default));
        assert!(nobody.organization_may_change);

        // The organization's choice wins where every rule above lets it change the setting.
        let own = resolve_config(key, rule(json!(true), true), None, Some(json!(false)));
        assert_eq!((own.value, own.decided_by), (json!(false), ConfigLevel::Organization));

        // A locked platform rule decides, whatever the organization chose.
        let locked = resolve_config(key, rule(json!(true), false), None, Some(json!(false)));
        assert_eq!((locked.value, locked.decided_by), (json!(true), ConfigLevel::Platform));
        assert!(!locked.organization_may_change);

        // The platform's rule for one organization replaces its rule for every organization,
        // locked or not, and its own lock is what counts.
        let for_one = resolve_config(
            key,
            rule(json!(true), false),
            rule(json!(false), false),
            Some(json!(true)),
        );
        assert_eq!(
            (for_one.value, for_one.decided_by),
            (json!(false), ConfigLevel::PlatformForOrganization)
        );
        assert!(!for_one.organization_may_change);

        let unlocked_for_one = resolve_config(
            key,
            rule(json!(true), false),
            rule(json!(false), true),
            Some(json!(true)),
        );
        assert_eq!(
            (unlocked_for_one.value, unlocked_for_one.decided_by),
            (json!(true), ConfigLevel::Organization)
        );

        // A value of the wrong type counts as not chosen.
        let wrong = resolve_config(key, rule(json!("yes"), false), None, Some(json!(true)));
        assert_eq!(
            (wrong.value, wrong.decided_by),
            (json!(true), ConfigLevel::Organization)
        );
    }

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
