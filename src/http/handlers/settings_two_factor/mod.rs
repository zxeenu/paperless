//! A person's own two-factor sign-in: setting it up, turning it off, and the page for both. The
//! first code confirming it is `settings_two_factor_confirmations`; new recovery codes are
//! `settings_two_factor_recovery_codes`.
//!
//! These routes skip the organization membership check, so platform admins reach them on the
//! platform domain, and skip `ensure_two_factor`, which sends people here.

pub mod destroy_action;
pub mod show_page;
pub mod store_action;

use laravel::hash::Password;

/// The flash key carrying new recovery codes, shown once.
pub const RECOVERY_CODES: &str = "recovery_codes";

/// Their current password, asked before changing how they sign in.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    #[schemars(with = "String")]
    pub current_password: Password,
}
