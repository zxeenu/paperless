//! Live updates over Reverb. Every channel is a presence channel, so Reverb knows whose each
//! connection is, and [`disconnect`] can close someone's connections the moment they lose access;
//! their browser reconnects, and the channels they may no longer join refuse them.

use hmac::{Hmac, KeyInit, Mac};
use laravel::broadcast::Member;
use laravel::config::broadcasting::{ConnectionConfig, Reverb};
use laravel::db::sqlx::types::uuid;
use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::json;
use sha2::Sha256;

use crate::models::User;

/// How `user` appears on a channel: an id derived from theirs that other members can't trace back
/// to them, and nothing else, so a channel's member list shows how many are listening, not who.
pub fn member(user: &User) -> laravel::Result<Member> {
    Member::new(member_id(user.id), json!({}))
}

/// The id `user_id` subscribes under, the same every time, so it can be disconnected.
pub fn member_id(user_id: uuid::Uuid) -> String {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let signature = sign(key.as_bytes(), &format!("reverb-member:{user_id}"));

    signature[..32].to_string()
}

/// Closes every live connection of `user_id`, after they were removed from an organization or
/// disabled. Never fails the change that called it: Reverb being unreachable means their
/// connections are down already, so it's only logged.
pub async fn disconnect(user_id: uuid::Uuid) {
    let config = laravel::config();
    let Ok(ConnectionConfig::Reverb(settings)) = config.broadcasting.connection(&config.broadcasting.default) else {
        return;
    };

    if let Err(error) = terminate(settings, &member_id(user_id)).await {
        tracing::warn!(%user_id, %error, "Couldn't close a user's live connections");
    }
}

/// Reverb's `terminate_connections`, signed like the Pusher HTTP API: the method, path and sorted
/// query under the app secret. The body is empty, so there's no `body_md5`.
async fn terminate(settings: &Reverb, member_id: &str) -> laravel::Result<()> {
    let path = format!("/apps/{}/users/{member_id}/terminate_connections", settings.app_id);
    let query = [
        ("auth_key", settings.key.clone()),
        ("auth_timestamp", laravel::now().timestamp().as_second().to_string()),
        ("auth_version", "1.0".to_string()),
    ];
    let canonical = query
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    let signature = sign(settings.secret.as_bytes(), &format!("POST\n{path}\n{canonical}"));

    client::post(format!("{}{path}", settings.endpoint.trim_end_matches('/')))
        .query(query.iter().chain([&("auth_signature", signature)]).collect::<Vec<_>>())
        .timeout(5.seconds())
        .ensure_successful()
        .await?;

    Ok(())
}

/// HMAC-SHA256 of `message` under `key`, as lowercase hex.
fn sign(key: &[u8], message: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(message.as_bytes());

    mac.finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::sign;

    #[test]
    fn signs_like_the_pusher_http_api_example() {
        let string_to_sign = "POST\n/apps/3/events\nauth_key=278d425bdf160c739803&auth_timestamp=1353088179&auth_version=1.0&body_md5=ec365a775a4cd0599faeb73354201b6f";

        assert_eq!(
            sign(b"7ad3773142a6692b25b8", string_to_sign),
            "da454824c97ba181a32ccc17a72625ba02771f50b50e1e7430e47a1f3f457e6c"
        );
    }
}
