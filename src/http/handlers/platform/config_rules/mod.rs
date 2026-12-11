//! The platform's rules for organization settings (`ConfigKey`): a value for every organization,
//! and whether organizations may change it. Its rules for one organization are in
//! `tenant_config_rules`.

pub mod destroy_action;
pub mod update_action;

use laravel::validation::{InvalidInput, Validate};
use serde::Deserialize;

use crate::models::{ConfigKey, ConfigKeyDefinition, RuleSetting};

/// The value the platform sets, whether the organization may change it, and whether it sees the
/// setting at all.
#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct UpdateConfigRuleRequest {
    pub value: serde_json::Value,
    pub overridable: bool,
    /// Leaves the setting out of the organization's own settings, locked. Defaults to shown.
    #[serde(default)]
    pub hidden: bool,
}

impl UpdateConfigRuleRequest {
    pub fn setting(&self) -> RuleSetting {
        RuleSetting {
            value: self.value.clone(),
            overridable: self.overridable && !self.hidden,
            hidden: self.hidden,
        }
    }
}

/// Refuses (`422`) a value that doesn't fit the setting's type.
pub fn ensure_fits(key: ConfigKey, value: &serde_json::Value) -> laravel::Result<()> {
    if let Err(message) = key.check(value) {
        let mut errors = InvalidInput::new();
        errors.add("value", message);
        return Err(errors.into());
    }

    Ok(())
}
