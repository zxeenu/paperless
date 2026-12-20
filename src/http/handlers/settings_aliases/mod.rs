//! The signed-in person's name in the organization's other languages, from Settings.

pub mod update_action;

use laravel::validation::InvalidInput;

use crate::models::Language;
use crate::text;

/// A name in each language the form offers; an empty name removes it.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateAliasesRequest {
    #[validate(max_items(20))]
    pub aliases: Vec<AliasInput>,
}

#[laravel::input]
#[derive(schemars::JsonSchema)]
pub struct AliasInput {
    /// A language code the organization uses, such as `dv`.
    #[validate(required, max_length(20))]
    pub code: String,
    /// Empty or left out removes the name.
    #[validate(max_length(255))]
    pub name: Option<String>,
}

const MAX_NAME_LENGTH: usize = 255;

impl UpdateAliasesRequest {
    /// Each name to save, cleaned, by language (`None` to remove it), for languages in `offered`
    /// only. Errors go on `aliases.<code>`.
    pub(crate) fn names<'a>(&self, offered: &'a [Language]) -> laravel::Result<Vec<(&'a Language, Option<String>)>> {
        names(&self.aliases, offered)
    }
}

/// Each of `aliases`, cleaned, by language (`None` for an empty name), for languages in `offered`
/// only. Errors go on `aliases.<code>`.
pub(crate) fn names<'a>(
    aliases: &[AliasInput],
    offered: &'a [Language],
) -> laravel::Result<Vec<(&'a Language, Option<String>)>> {
    let mut errors = InvalidInput::new();
    let mut names = Vec::new();

    {
        for alias in aliases {
            let field = format!("aliases.{}", alias.code);
            let Some(language) = offered.iter().find(|language| language.code == alias.code) else {
                errors.add(&field, crate::tr!("settings.yourOrganizationDoesntUse"));
                continue;
            };
            if names
                .iter()
                .any(|(seen, _): &(&Language, _)| seen.code == language.code)
            {
                errors.add(&field, crate::tr!("settings.giveEachLanguageOnce"));
                continue;
            }
            let name = text::clean_line(alias.name.as_deref().unwrap_or_default());
            if name.chars().count() > MAX_NAME_LENGTH {
                errors.add(&field, crate::tr!("settings.mustBe255Characters"));
                continue;
            }
            names.push((language, Some(name).filter(|name| !name.is_empty())));
        }
    }

    if errors.is_empty() {
        Ok(names)
    } else {
        Err(errors.into())
    }
}
