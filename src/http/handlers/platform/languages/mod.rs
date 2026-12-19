//! The languages organizations may use besides English.

pub mod languages_page;
pub mod store_action;
pub mod update_action;

use laravel::validation::InvalidInput;

use crate::models::{Language, LanguageDirection};

/// A new language, as the add form sends it.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct StoreLanguageRequest {
    /// A language code such as `dv` or `pt-br`; it can't be changed later.
    #[transform(lowercase)]
    #[validate(required, max_length(20), unique(Language::code))]
    pub code: String,
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, max_length(100))]
    pub native_name: String,
    #[validate(required)]
    pub direction: LanguageDirection,
}

impl StoreLanguageRequest {
    /// Refuses English, which is built in, and anything that isn't shaped like a language code.
    pub(crate) fn ensure_valid(&self) -> laravel::Result<()> {
        let code = self.code.trim();
        let message = if code == Language::ENGLISH {
            Some("English is built in, so it can't be added.")
        } else if !Language::is_code(code) {
            Some("Use a language code such as dv, or pt-br for a regional variant.")
        } else {
            None
        };

        match message {
            Some(message) => {
                let mut errors = InvalidInput::new();
                errors.add("code", message);
                Err(errors.into())
            }
            None => Ok(()),
        }
    }
}

/// A language's names, direction, and whether it's turned on.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateLanguageRequest {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, max_length(100))]
    pub native_name: String,
    #[validate(required)]
    pub direction: LanguageDirection,
    pub enabled: bool,
}
