//! Single-use links that carry a sign-in from one host to another, because the session cookie
//! doesn't cross hosts.

use laravel::time::ToSpan;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Stores `handoff` under `prefix` for a minute and returns the token that redeems it.
pub async fn issue(prefix: &str, handoff: &impl Serialize) -> laravel::Result<String> {
    let token = laravel::str::random(48);
    laravel::cache::put(&key(prefix, &token), handoff, 1.minute()).await?;

    Ok(token)
}

/// Takes the handoff stored under `prefix`, so its link works once.
pub async fn redeem<T: DeserializeOwned>(prefix: &str, token: &str) -> laravel::Result<Option<T>> {
    laravel::cache::pull(&key(prefix, token)).await
}

fn key(prefix: &str, token: &str) -> String {
    format!("{prefix}:{token}")
}
