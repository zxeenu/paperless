use laravel::auth::{Passwords, ResetPasswordEmail};
use laravel::mail;

use crate::http::cross_domain::url_on;
use crate::models::User;

/// The flash key carrying a new account's password link back to the page that created it.
pub const PASSWORD_RESET_LINK: &str = "password_reset_link";

/// Emails `user` a link to choose a new password, which opens on `domain`, where they sign in.
/// Returns the link, so whoever sent it can also hand it over directly.
pub async fn send_reset_link(
    passwords: &Passwords<User>,
    user: &User,
    current_url: &str,
    domain: &str,
) -> laravel::Result<Option<String>> {
    let mut link = None;

    passwords
        .send_reset_link_with(&user.email, async |recipient, token| {
            let path = format!(
                "/reset-password/{token}?email={}",
                urlencoding::encode(&recipient.email)
            );
            let url = url_on(current_url, domain, &path);
            link = Some(url.clone());

            mail::to(&recipient).queue(ResetPasswordEmail { url, token }).await
        })
        .await?;

    Ok(link)
}
