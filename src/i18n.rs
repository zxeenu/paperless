//! What the server says, in the reader's language. Messages are keys into dictionaries per
//! language, laid out as the frontend's are: `resources/lang/<code>/<namespace>.json`, nested, with
//! `{{name}}` where values go. A key a language lacks falls back to English.
//!
//! - `tr!` translates into the request's language: the one the page is shown in, which the
//!   browser sends in the `language` cookie (`localize` middleware). Platform pages stay English.
//! - `text!` keeps a message to translate later, such as a notification, which goes out in its
//!   organization's notification language rather than the sender's.
//! - The framework's validation messages are translated as they leave (`validation_message`),
//!   by the rule they were made from, under `validation.*`.
//!
//! `tests/translations.rs` fails when a key is missing in a language, its values differ between
//! languages, or nothing uses it.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::LazyLock;

pub const ENGLISH: &str = "en";

/// The languages with dictionaries, by code, and whether they're written right to left.
pub const LANGUAGES: &[(&str, bool)] = &[(ENGLISH, false), ("dv", true)];

macro_rules! namespaces {
    ($($namespace:literal),+ $(,)?) => {
        /// Each namespace's dictionary in English and in Dhivehi.
        pub const DICTIONARIES: &[(&str, &str, &str)] = &[$((
            $namespace,
            include_str!(concat!("../resources/lang/en/", $namespace, ".json")),
            include_str!(concat!("../resources/lang/dv/", $namespace, ".json")),
        )),+];
    };
}

namespaces!(
    "billing",
    "documents",
    "folders",
    "legal",
    "mail",
    "notifications",
    "organization",
    "registration",
    "settings",
    "signatures",
    "auth",
    "users",
    "validation",
    "workflows",
);

/// Every message by language, then by its full key (`namespace.path.to.key`).
static MESSAGES: LazyLock<HashMap<&'static str, HashMap<String, String>>> = LazyLock::new(|| {
    let mut languages: HashMap<&str, HashMap<String, String>> = HashMap::new();
    for (namespace, english, dhivehi) in DICTIONARIES {
        for (code, json) in [(ENGLISH, english), ("dv", dhivehi)] {
            let tree: serde_json::Value = serde_json::from_str(json)
                .unwrap_or_else(|error| panic!("resources/lang/{code}/{namespace}.json isn't JSON: {error}"));
            flatten(namespace, &tree, languages.entry(code).or_default());
        }
    }
    languages
});

fn flatten(prefix: &str, tree: &serde_json::Value, into: &mut HashMap<String, String>) {
    match tree {
        serde_json::Value::Object(entries) => {
            for (key, value) in entries {
                flatten(&format!("{prefix}.{key}"), value, into);
            }
        }
        serde_json::Value::String(message) => {
            into.insert(prefix.to_string(), message.clone());
        }
        other => panic!("{prefix} in resources/lang is {other}, not a message"),
    }
}

/// Every key and its message in `code`, as the dictionaries have them.
pub fn messages(code: &str) -> &'static HashMap<String, String> {
    &MESSAGES[supported(code)]
}

const CONTEXT_KEY: &str = "language";

/// `code` if the server speaks it, else English.
pub fn supported(code: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|(supported, _)| *supported == code)
        .map_or(ENGLISH, |(supported, _)| supported)
}

/// Whether `code` is written right to left.
pub fn rtl(code: &str) -> bool {
    LANGUAGES.iter().any(|(supported, rtl)| *supported == code && *rtl)
}

/// The language of the request or job being handled: English unless `localize` or `in_language`
/// chose another.
pub fn current() -> &'static str {
    laravel::context::get_hidden::<String>(CONTEXT_KEY).map_or(ENGLISH, |code| supported(&code))
}

/// Makes `code` the language for the rest of the request or job, as `localize` does.
pub fn set(code: &str) {
    laravel::context::add_hidden(CONTEXT_KEY, supported(code));
}

/// Runs `work` in `code`, then goes back to the language before: for mail to someone whose
/// language isn't the request's.
pub async fn in_language<T>(code: &str, work: impl AsyncFnOnce() -> T) -> T {
    let before = current();
    set(code);
    let result = work().await;
    set(before);
    result
}

/// The message at `key` in `code`, or in English when `code` lacks it.
pub fn message(code: &str, key: &str) -> Option<&'static str> {
    messages(code)
        .get(key)
        .or_else(|| messages(ENGLISH).get(key))
        .map(String::as_str)
}

/// The message at `key` in `code`, with each `{{name}}` filled in from `values`, each value kept
/// in its own direction inside right-to-left text so a name or email in Latin letters reads as
/// it should. A key no dictionary has comes back as itself, which the translations test catches.
pub fn translate(code: &str, key: &str, values: &[(&str, String)]) -> String {
    let Some(template) = message(code, key) else {
        return key.to_string();
    };
    let rtl = rtl(code);
    fill(template, |name| {
        values
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, value)| if rtl { isolate(value) } else { value.clone() })
    })
}

fn isolate(value: &str) -> String {
    if value.is_empty() {
        String::new()
    } else {
        format!("\u{2068}{value}\u{2069}")
    }
}

/// `template` with each `{{name}}` replaced by `value(name)`, in one pass, so a value that itself
/// contains `{{name}}` stays as it is. A name without a value is left as it was.
fn fill(template: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        filled.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after
            .find("}}")
            .and_then(|end| Some((end, value(after[..end].trim())?)))
        {
            Some((end, found)) => {
                filled.push_str(&found);
                rest = &after[end + 2..];
            }
            None => {
                filled.push_str("{{");
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}

/// The names of the `{{name}}` values a message takes.
pub fn placeholder_names(template: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else { break };
        names.push(after[..end].trim().to_string());
        rest = &after[end + 2..];
    }
    names.sort();
    names.dedup();
    names
}

/// A message to translate later, in whichever language its reader gets:
/// `text!("notifications.uploadFailed.title", name = document.original_filename)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    key: &'static str,
    values: Vec<(&'static str, String)>,
}

impl Text {
    pub fn new(key: &'static str, values: Vec<(&'static str, String)>) -> Self {
        Self { key, values }
    }

    /// The message in `code`.
    pub fn in_language(&self, code: &str) -> String {
        translate(code, self.key, &self.values)
    }

    /// The message in English, as logs and tests read it.
    pub fn english(&self) -> String {
        self.in_language(ENGLISH)
    }
}

/// `t("mail.key", name=value)` in email templates: the message in the email's `language`.
pub fn template_message(
    state: &laravel::view::minijinja::State,
    key: String,
    values: laravel::view::minijinja::value::Kwargs,
) -> Result<String, laravel::view::minijinja::Error> {
    let code = template_language(state);
    let mut filled = Vec::new();
    for name in values.args() {
        let value: laravel::view::minijinja::Value = values.get(name)?;
        filled.push((name, value.to_string()));
    }
    values.assert_all_used()?;
    Ok(translate(&code, &key, &filled))
}

/// `direction()` in email templates: `rtl` or `ltr`, for the email's `language`, as `dir` takes it.
pub fn template_direction(state: &laravel::view::minijinja::State) -> &'static str {
    if rtl(&template_language(state)) { "rtl" } else { "ltr" }
}

fn template_language(state: &laravel::view::minijinja::State) -> String {
    state
        .lookup("language")
        .and_then(|language| language.as_str().map(str::to_string))
        .unwrap_or_else(|| ENGLISH.to_string())
}

/// A value as text, for `tr!` and `text!`.
pub fn value(value: &dyn Display) -> String {
    value.to_string()
}

/// A message in the request's language: `tr!("users.groupSaved", group = group.name)`.
#[macro_export]
macro_rules! tr {
    ($key:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::i18n::translate(
            $crate::i18n::current(),
            $key,
            &[$((::core::stringify!($name), $crate::i18n::value(&$value))),*],
        )
    };
}

/// A message to translate later, as `tr!` takes it.
#[macro_export]
macro_rules! text {
    ($key:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::i18n::Text::new(
            $key,
            ::std::vec![$((::core::stringify!($name), $crate::i18n::value(&$value))),*],
        )
    };
}

/// The framework's messages for the rules and types this app validates with, as it writes them
/// (`:attribute` and the like where it fills values in), and their keys under `validation`. A
/// rule added to a request needs its message here and in the dictionaries.
pub const VALIDATION_MESSAGES: &[(&str, &str)] = &[
    ("required", "The :attribute field is required."),
    ("string", "The :attribute field must be a string."),
    ("integer", "The :attribute field must be an integer."),
    ("numeric", "The :attribute field must be a number."),
    ("boolean", "The :attribute field must be true or false."),
    ("array", "The :attribute field must be an array."),
    ("uuid", "The :attribute field must be a valid UUID."),
    ("email", "The :attribute field must be a valid email address."),
    (
        "maxLength",
        "The :attribute field must not be greater than :max characters.",
    ),
    ("minLength", "The :attribute field must be at least :min characters."),
    ("maxValue", "The :attribute field must not be greater than :max."),
    ("minValue", "The :attribute field must be at least :min."),
    ("maxItems", "The :attribute field must not have more than :max items."),
    ("distinct", "The :attribute field has a duplicate value."),
    ("confirmed", "The :attribute field confirmation does not match."),
    (
        "alphaDash",
        "The :attribute field must only contain letters, numbers, dashes, and underscores.",
    ),
    ("unique", "The :attribute has already been taken."),
    ("in", "The selected :attribute is invalid."),
    ("currentPassword", "The password is incorrect."),
    ("invalid", "The given data was invalid."),
];

/// A validation message in `code`. The framework's are matched to the rule they were made from
/// and written from `validation.<rule>`, with the field's name from `validation.attributes`
/// where it's there; ours are already in the request's language, and pass through.
pub fn validation_message(code: &str, text: &str) -> String {
    if code == ENGLISH {
        return text.to_string();
    }

    for (rule, english) in VALIDATION_MESSAGES {
        let Some(values) = placeholders(english, text) else {
            continue;
        };
        let values: Vec<(&str, String)> = values
            .into_iter()
            .map(|(name, value)| {
                let value = if name.eq_ignore_ascii_case("attribute") {
                    message(code, &format!("validation.attributes.{}", value.to_lowercase()))
                        .map_or(value, str::to_string)
                } else {
                    value
                };
                (name, value)
            })
            .collect();
        return translate(code, &format!("validation.{rule}"), &values);
    }

    text.to_string()
}

/// The values `message` has where `template` has `:name` placeholders, if it was made from it.
fn placeholders(template: &str, message: &str) -> Option<Vec<(&'static str, String)>> {
    let mut pieces = Vec::new();
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find(':') {
        pieces.push(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(after.len());
        names.push(match &after[..end] {
            "attribute" | "Attribute" | "ATTRIBUTE" => "attribute",
            "max" => "max",
            "min" => "min",
            _ => "value",
        });
        rest = &after[end..];
    }
    pieces.push(rest);
    read_back(&pieces, names, message)
}

/// The values `message` has where `template` has `{{name}}`, if it was made from it.
fn values_in<'a>(template: &'a str, message: &str) -> Option<Vec<(&'a str, String)>> {
    let mut pieces = Vec::new();
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        pieces.push(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}")?;
        names.push(after[..end].trim());
        rest = &after[end + 2..];
    }
    pieces.push(rest);
    read_back(&pieces, names, message)
}

/// Each name's value in `message`, which has `pieces` around them in order.
fn read_back<N>(pieces: &[&str], names: Vec<N>, message: &str) -> Option<Vec<(N, String)>> {
    let mut remaining = message.strip_prefix(pieces[0])?;
    let mut values = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        let piece = pieces[index + 1];
        let last = index + 2 == pieces.len();
        let end = match (piece.is_empty(), last) {
            (true, _) => remaining.len(),
            (false, true) => remaining.strip_suffix(piece).map(str::len)?,
            (false, false) => remaining.find(piece)?,
        };
        if end == 0 {
            return None;
        }
        values.push((name, remaining[..end].to_string()));
        remaining = &remaining[end + piece.len()..];
    }
    remaining.is_empty().then_some(values)
}

/// Why a file was refused, in `code`. Reasons are short English phrases ("isn't a PDF", "is
/// larger than 25 MB") made where the file is checked, partly in the upload sandbox; each has its
/// key under `documents.refusals`, which this finds by the English. One without stays English.
pub fn refusal(code: &str, reason: &str) -> String {
    for (key, english) in messages(ENGLISH) {
        if !key.starts_with("documents.refusals.") {
            continue;
        }
        if let Some(values) = values_in(english, reason) {
            return translate(code, key, &values);
        }
    }
    reason.to_string()
}

/// The framework's summary of a JSON validation failure, "<first message> (and 2 more errors)",
/// in `code`.
pub fn validation_summary(code: &str, summary: &str) -> String {
    let (first, more) = match summary.rsplit_once(" (and ") {
        Some((first, tail)) => {
            let count = tail.trim_end_matches(')').split(' ').next().unwrap_or_default();
            (first, count.parse::<u32>().ok())
        }
        None => (summary, None),
    };
    let first = validation_message(code, first);
    match more {
        Some(count) => translate(
            code,
            "validation.andMore",
            &[("first", first), ("count", count.to_string())],
        ),
        None => first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frameworks_messages_are_read_back_into_their_values() {
        assert_eq!(
            placeholders(
                "The :attribute field must not be greater than :max characters.",
                "The display name field must not be greater than 255 characters."
            ),
            Some(vec![("attribute", "display name".into()), ("max", "255".into())])
        );
        assert_eq!(
            placeholders("The :attribute field is required.", "The name field must be a string."),
            None
        );
        assert_eq!(
            placeholders("The password is incorrect.", "The password is incorrect."),
            Some(vec![])
        );
    }

    #[test]
    fn values_go_where_their_names_say() {
        assert_eq!(
            fill("{{b}} before {{a}}, {{c}} kept", |name| match name {
                "a" => Some("1".into()),
                "b" => Some("2".into()),
                _ => None,
            }),
            "2 before 1, {{c}} kept"
        );
    }
}
