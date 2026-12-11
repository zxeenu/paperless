use laravel::http::{Next, Request, Response, middleware};
use serde_json::{Map, Value};

use crate::text::{clean_line, clean_text};

/// Fields that may run over several lines, by name at any depth: reasons, comments and
/// descriptions keep their line breaks. A setting's `value` is one too, since some are messages.
const MULTI_LINE_FIELDS: [&str; 5] = ["reason", "comment", "description", "body", "value"];

/// Fields never touched, by a part of their name: they must arrive exactly as typed. A signing
/// `confirmation` may be the person's password.
const EXACT_FIELDS: [&str; 4] = ["password", "secret", "token", "confirmation"];

/// Fields an empty string is kept for rather than turned into `null`, matching
/// `ConvertEmptyStringsToNull` in `app.rs`.
const EMPTY_ALLOWED_FIELDS: [&str; 1] = ["value"];

/// Cleans every string a web request sends before validation reads it: Unicode NFC, no control
/// characters, no right-to-left overrides or zero-width characters, whitespace collapsed, line
/// breaks kept only in multi-line fields (see [`crate::text`]). A string with nothing left
/// becomes `null`, so `required` refuses it.
#[middleware]
pub async fn clean_text_input(mut request: Request, next: Next) -> Response {
    request.transform_input(clean_object);
    next.run(request).await
}

fn clean_object(input: &mut Map<String, Value>) {
    for (field, value) in input.iter_mut() {
        clean_value(field, value);
    }
}

fn clean_value(field: &str, value: &mut Value) {
    if EXACT_FIELDS.iter().any(|exact| field.contains(exact)) {
        return;
    }

    match value {
        Value::String(text) => {
            let cleaned = if MULTI_LINE_FIELDS.contains(&field) {
                clean_text(text)
            } else {
                clean_line(text)
            };
            *value = if cleaned.is_empty() && !text.is_empty() && !EMPTY_ALLOWED_FIELDS.contains(&field) {
                Value::Null
            } else {
                Value::String(cleaned)
            };
        }
        Value::Array(items) => {
            for item in items {
                clean_value(field, item);
            }
        }
        Value::Object(object) => clean_object(object),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn cleaned(input: Value) -> Value {
        let Value::Object(mut object) = input else {
            unreachable!()
        };
        clean_object(&mut object);
        Value::Object(object)
    }

    #[test]
    fn every_string_is_cleaned_by_what_kind_of_field_it_is() {
        assert_eq!(
            cleaned(json!({
                "name": "  Finance\u{202E}  team\n",
                "reason": "Wrong file.\r\nPlease\u{0000} re-upload.",
                "levels": [{ "name": "Level\u{200B} one", "signatories": ["a\u{FEFF}"] }],
                "password": " \u{200B}keep me exactly ",
                "confirmation": "p\u{00E9}ss\u{200B}",
                "invisible": "\u{200B}\u{202E}",
                "value": "",
                "count": 3,
            })),
            json!({
                "name": "Finance team",
                "reason": "Wrong file.\nPlease re-upload.",
                "levels": [{ "name": "Level one", "signatories": ["a"] }],
                "password": " \u{200B}keep me exactly ",
                "confirmation": "p\u{00E9}ss\u{200B}",
                "invisible": null,
                "value": "",
                "count": 3,
            })
        );
    }
}
