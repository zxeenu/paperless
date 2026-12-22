//! Self-service sign-up, while the `registration` feature is on: an account, a code emailed to prove
//! the address, then an organization on its own subdomain of the platform domain.
//!
//! Nothing is written to the database until the last step, so an abandoned sign-up leaves no
//! account behind to block the address. Until then, the sign-up lives in the session.

use laravel::db::sqlx::types::uuid;
use laravel::hash::{self, Password};
use laravel::mail::{self, Mailable};
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::config::domains::Domains;
use crate::features;
use crate::models::Tenant;

pub const SESSION_KEY: &str = "registration";

/// How many times a code may be tried before a new one must be sent.
const MAX_ATTEMPTS: u32 = 5;

/// How many codes may be tried for one email in an hour, however many are sent.
const MAX_HOURLY_ATTEMPTS: u32 = 30;

/// How long a code works.
const CODE_MINUTES: i64 = 10;

/// Subdomains the platform serves itself, or that people would mistake for it.
const RESERVED_SUBDOMAINS: &[&str] = &[
    "admin", "api", "app", "assets", "auth", "help", "login", "mail", "platform", "register", "s3", "static", "status",
    "support", "vite", "www", "ws",
];

/// Whether `host` takes sign-ups: only the platform domain, and only while they're switched on.
pub async fn registration_open(host: &str) -> laravel::Result<bool> {
    let on_platform = host.eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform);

    Ok(on_platform && laravel::feature::active(features::registration).await?)
}

/// A sign-up in progress, kept in the session.
#[derive(Serialize, Deserialize)]
pub struct PendingRegistration {
    pub name: String,
    pub email: String,
    pub password_hash: String,
    pub code_hash: String,
    pub code_expires_at: Timestamp,
    /// What its tries are counted under.
    pub code_id: uuid::Uuid,
    /// Set once the emailed code was entered.
    pub verified: bool,
}

impl PendingRegistration {
    /// Starts a sign-up and emails its code.
    pub async fn start(name: String, email: String, password: &Password) -> laravel::Result<Self> {
        throttle_codes(&email).await?;

        let password_hash = hash::make(password).await?.into_string();
        let code = new_code();
        let pending = Self {
            name,
            email,
            password_hash,
            code_hash: hash::make(&code).await?.into_string(),
            code_expires_at: code_expiry(),
            code_id: laravel::str::uuid(),
            verified: false,
        };
        pending.email_code(code).await?;

        Ok(pending)
    }

    /// Replaces the code and emails the new one.
    pub async fn renew_code(&mut self) -> laravel::Result<()> {
        throttle_codes(&self.email).await?;

        let code = new_code();
        self.code_hash = hash::make(&code).await?.into_string();
        self.code_expires_at = code_expiry();
        self.code_id = laravel::str::uuid();

        self.email_code(code).await
    }

    async fn email_code(&self, code: String) -> laravel::Result<()> {
        mail::to(self.email.as_str())
            .queue(RegistrationCodeEmail {
                name: self.name.clone(),
                code,
            })
            .await?;

        Ok(())
    }

    /// Counts a try at the code and says whether it may be checked. Counted outside the session,
    /// and before the code is checked, so requests sent at once don't all get in under the limit.
    pub async fn may_try_code(&self) -> laravel::Result<bool> {
        let this_code = rate_limit::attempt(
            &format!("registration-try:{}", self.code_id),
            Limit::per(MAX_ATTEMPTS, CODE_MINUTES.minutes()),
        )
        .await?;
        if this_code.is_err() {
            return Ok(false);
        }

        let email = format!("registration-tries:{}", self.email);
        rate_limit::attempt(&email, Limit::per_hour(MAX_HOURLY_ATTEMPTS)).await??;
        Ok(true)
    }

    pub fn code_has_expired(&self) -> bool {
        self.code_expires_at < laravel::now().timestamp()
    }
}

#[derive(Mailable)]
#[mail(subject = "Your Paperless code is {code}")]
pub struct RegistrationCodeEmail {
    pub name: String,
    pub code: String,
}

/// Refuses with `429` more than three codes a minute for one email.
async fn throttle_codes(email: &str) -> laravel::Result<()> {
    rate_limit::attempt(&format!("registration-code:{email}"), Limit::per_minute(3)).await??;
    Ok(())
}

fn new_code() -> String {
    // A v4 UUID has 122 random bits, so the remainder is as good as uniform.
    format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000)
}

fn code_expiry() -> Timestamp {
    (laravel::now() + CODE_MINUTES.minutes()).timestamp()
}

/// The subdomain an organization called `name` gets: lowercase letters, digits and single dashes.
pub fn subdomain_for(name: &str) -> String {
    let mut subdomain = String::new();

    for character in name.trim().to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            subdomain.push(character);
        } else if !subdomain.is_empty() && !subdomain.ends_with('-') {
            subdomain.push('-');
        }
    }

    // A DNS label is at most 63 characters.
    subdomain.truncate(63);
    subdomain.trim_end_matches('-').to_string()
}

/// The host an organization on `subdomain` is served at.
pub fn domain_for(subdomain: &str) -> String {
    format!(
        "{subdomain}.{}",
        laravel::config().section::<Domains>().platform.to_lowercase()
    )
}

/// Why `subdomain` can't be used, if it can't.
pub async fn subdomain_problem(subdomain: &str) -> laravel::Result<Option<&'static str>> {
    if subdomain.len() < 3 {
        return Ok(Some("Use at least 3 letters or digits."));
    }

    if RESERVED_SUBDOMAINS.contains(&subdomain) {
        return Ok(Some("This name is reserved. Try another."));
    }

    let taken = Tenant::query()
        .filter(Tenant::slug.eq(subdomain) | Tenant::domain.eq(domain_for(subdomain)))
        .exists()
        .await?;

    Ok(taken.then_some("An organization already uses this name. Try another."))
}

/// A new organization's first sign-in, carried from the platform domain to its own domain by a
/// single-use link, because the session cookie doesn't cross hosts.
#[derive(Serialize, Deserialize)]
pub struct SignInHandoff {
    pub user_id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
}

fn handoff_key(token: &str) -> String {
    format!("registration-handoff:{token}")
}

/// Stores the handoff for a minute and returns the token that redeems it.
pub async fn issue_handoff(handoff: &SignInHandoff) -> laravel::Result<String> {
    let token = laravel::str::random(48);
    laravel::cache::put(&handoff_key(&token), handoff, 1.minute()).await?;

    Ok(token)
}

/// Takes the handoff, so its link works once.
pub async fn redeem_handoff(token: &str) -> laravel::Result<Option<SignInHandoff>> {
    laravel::cache::pull(&handoff_key(token)).await
}

#[cfg(test)]
mod tests {
    use super::subdomain_for;

    #[test]
    fn subdomains_keep_letters_and_digits_joined_by_single_dashes() {
        assert_eq!(subdomain_for("Acme"), "acme");
        assert_eq!(subdomain_for("  Northwind Traders, Ltd. "), "northwind-traders-ltd");
        assert_eq!(subdomain_for("A & B -- Co"), "a-b-co");
        assert_eq!(subdomain_for("Café 42"), "caf-42");
        assert_eq!(subdomain_for("---"), "");
        assert_eq!(subdomain_for(&"x".repeat(80)).len(), 63);
    }
}
