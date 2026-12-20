use std::collections::BTreeSet;
use std::path::Path;

use app::i18n::{self, ENGLISH, LANGUAGES};

/// Every key the server's code names, outside comments: in `tr!`, `text!` and the template
/// function `t`, and the ones handed around to be translated later (`allow_with`, `describe`,
/// settings checks), which are camel-cased or nested. That leaves out setting, permission and
/// column names such as `notifications.mode`, `users.manage` and `users.email`.
fn keys_in_code() -> BTreeSet<String> {
    let namespaces: BTreeSet<&str> = i18n::messages(ENGLISH)
        .keys()
        .filter_map(|key| key.split('.').next())
        .collect();
    let mut keys = BTreeSet::new();
    for root in ["src", "resources/views"] {
        visit(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(root).as_path(),
            &mut |text| {
                let code: String = text
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("//"))
                    .collect::<Vec<_>>()
                    .join("\n");
                let pieces: Vec<&str> = code.split('"').collect();
                for (index, quoted) in pieces.iter().enumerate().skip(1).step_by(2) {
                    let Some((namespace, rest)) = quoted.split_once('.') else {
                        continue;
                    };
                    let shaped = namespaces.contains(namespace)
                        && !rest.is_empty()
                        && rest.split('.').all(|part| !part.is_empty())
                        && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
                    let before = pieces[index - 1].trim_end();
                    let translated = ["tr!(", "text!(", "t("].iter().any(|call| before.ends_with(call));
                    let named_like_a_message = rest.contains('.') || rest.chars().any(|c| c.is_ascii_uppercase());
                    if shaped && (translated || named_like_a_message) {
                        keys.insert(quoted.to_string());
                    }
                }
            },
        );
    }
    keys
}

fn visit(dir: &Path, read: &mut impl FnMut(&str)) {
    for entry in std::fs::read_dir(dir).expect("the folder is readable") {
        let path = entry.expect("the entry is readable").path();
        if path.is_dir() {
            visit(&path, read);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "rs" || extension == "html")
        {
            read(&std::fs::read_to_string(&path).expect("the file is readable"));
        }
    }
}

#[test]
fn every_key_the_code_uses_has_english() {
    let english = i18n::messages(ENGLISH);
    let missing: Vec<_> = keys_in_code()
        .into_iter()
        .filter(|key| !english.contains_key(key))
        .collect();

    assert!(missing.is_empty(), "no English for {missing:?}");
}

#[test]
fn every_english_message_is_used() {
    let used = keys_in_code();
    let unused: Vec<_> = i18n::messages(ENGLISH)
        .keys()
        // Matched against the framework's and the uploads' English, not named in code.
        .filter(|key| !key.starts_with("validation.") && !key.starts_with("documents.refusals."))
        .filter(|key| !used.contains(*key))
        .cloned()
        .collect();

    assert!(unused.is_empty(), "unused messages: {unused:?}");
}

#[test]
fn every_language_has_every_message_with_the_same_placeholders() {
    let english = i18n::messages(ENGLISH);
    for (code, _) in LANGUAGES.iter().filter(|(code, _)| *code != ENGLISH) {
        let messages = i18n::messages(code);
        let missing: Vec<_> = english.keys().filter(|key| !messages.contains_key(*key)).collect();
        assert!(missing.is_empty(), "{code} has no {missing:?}");

        let extra: Vec<_> = messages.keys().filter(|key| !english.contains_key(*key)).collect();
        assert!(extra.is_empty(), "{code} has {extra:?}, which English doesn't");

        for (key, template) in english {
            let names = |template: &str| i18n::placeholder_names(template).into_iter().collect::<BTreeSet<_>>();
            assert_eq!(
                names(&messages[key]),
                names(template),
                "{code} {key} names different values from English"
            );
        }
    }
}
