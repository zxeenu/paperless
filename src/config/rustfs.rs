use laravel::config::Section;
use laravel::config::app::Environment;
use subtle::ConstantTimeEq;

/// The token `.env.example` ships with, which must never reach a server.
pub const EXAMPLE_WEBHOOK_TOKEN: &str = "replace-with-a-long-random-secret";

/// The shortest webhook token allowed outside local development.
pub const MIN_WEBHOOK_TOKEN_LENGTH: usize = 32;

#[derive(Clone, Section)]
pub struct RustFs {
    #[env("RUSTFS_WEBHOOK_TOKEN", required)]
    pub webhook_token: String,

    /// The token being replaced, still accepted while RustFS moves to the new one. Empty once
    /// the rotation is done.
    #[env("RUSTFS_WEBHOOK_TOKEN_PREVIOUS")]
    pub previous_webhook_token: Option<String>,

    #[env("AWS_BUCKET", required)]
    pub bucket: String,

    /// RustFS's web console, linked for platform admins in local development.
    #[env("RUSTFS_CONSOLE_URL", default = "http://127.0.0.1:9003/rustfs/console/")]
    pub console_url: String,
}

impl RustFs {
    /// Whether `authorization` carries the webhook token, or the previous one during a rotation.
    /// Compared in constant time, so how long a refusal takes can't reveal how much of a guess
    /// was right.
    pub fn accepts(&self, authorization: &str) -> bool {
        let matches = |token: &str| bool::from(authorization.as_bytes().ct_eq(format!("Bearer {token}").as_bytes()));
        let previous = self
            .previous_webhook_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty());

        // Both are checked whatever the first answer, so timing doesn't say which one matched.
        let current = matches(&self.webhook_token);
        let previous = previous.is_some_and(matches);
        current | previous
    }

    /// Why the webhook token isn't good enough for `env`, if it isn't: anywhere but a developer's
    /// machine or the tests, it and any previous token must be long and not the example's.
    pub fn weak_token(&self, env: &Environment) -> Option<String> {
        if matches!(env, Environment::Local | Environment::Testing) {
            return None;
        }

        let problem = |name: &str, token: &str| {
            if token.trim() == EXAMPLE_WEBHOOK_TOKEN {
                Some(format!("{name} is the example value from .env.example"))
            } else if token.trim().len() < MIN_WEBHOOK_TOKEN_LENGTH {
                Some(format!("{name} is shorter than {MIN_WEBHOOK_TOKEN_LENGTH} characters"))
            } else {
                None
            }
        };

        problem("RUSTFS_WEBHOOK_TOKEN", &self.webhook_token).or_else(|| {
            self.previous_webhook_token
                .as_deref()
                .filter(|token| !token.trim().is_empty())
                .and_then(|token| problem("RUSTFS_WEBHOOK_TOKEN_PREVIOUS", token))
        })
    }
}

#[cfg(test)]
mod tests {
    use laravel::config::app::Environment;

    use super::*;

    fn config(token: &str, previous: Option<&str>) -> RustFs {
        RustFs {
            webhook_token: token.to_string(),
            previous_webhook_token: previous.map(str::to_string),
            bucket: "paperless".to_string(),
            console_url: String::new(),
        }
    }

    #[test]
    fn the_current_and_previous_tokens_are_accepted() {
        let rotating = config("new-token", Some("old-token"));
        assert!(rotating.accepts("Bearer new-token"));
        assert!(rotating.accepts("Bearer old-token"));
        assert!(!rotating.accepts("Bearer other"));
        assert!(!rotating.accepts("new-token"));

        // An empty previous token accepts nothing extra.
        assert!(!config("new-token", Some("")).accepts("Bearer "));
    }

    #[test]
    fn weak_tokens_are_refused_outside_development() {
        let long = "x".repeat(MIN_WEBHOOK_TOKEN_LENGTH);
        let production = Environment::Production;

        assert!(config(&long, None).weak_token(&production).is_none());
        assert!(config(&long, Some("")).weak_token(&production).is_none());
        assert!(config("short", None).weak_token(&production).is_some());
        assert!(config(EXAMPLE_WEBHOOK_TOKEN, None).weak_token(&production).is_some());
        assert!(config(&long, Some("short")).weak_token(&Environment::Staging).is_some());

        assert!(config("short", None).weak_token(&Environment::Local).is_none());
        assert!(config("short", None).weak_token(&Environment::Testing).is_none());
    }
}
