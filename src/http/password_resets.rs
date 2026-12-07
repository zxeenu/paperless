use laravel::auth::{Passwords, ResetPasswordEmail};
use laravel::mail;

use crate::http::cross_domain::url_on;
use crate::models::User;

/// Emails `user` a link to choose a new password, which opens on `domain`, where they sign in.
pub async fn send_reset_link(
    passwords: &Passwords<User>,
    user: &User,
    current_url: &str,
    domain: &str,
) -> laravel::Result<()> {
    passwords
        .send_reset_link_with(&user.email, async |recipient, token| {
            let path = format!(
                "/reset-password/{token}?email={}",
                urlencoding::encode(&recipient.email)
            );
            let url = url_on(current_url, domain, &path);

            mail::to(&recipient).queue(ResetPasswordEmail { url, token }).await
        })
        .await?;

    Ok(())
}
