use laravel::auth::{Passwords, ResetPasswordEmail};
use laravel::mail;

use crate::http::cross_domain::url_on;
use crate::http::handlers::public::reset_password_page;
use crate::models::User;

/// The flash key carrying a password link back to the page that made it.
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
            let url = reset_url(current_url, domain, &recipient.email, &token);
            link = Some(url.clone());

            mail::to(&recipient).queue(ResetPasswordEmail { url, token }).await
        })
        .await?;

    Ok(link)
}

/// Makes `user` a link to choose a new password without emailing it, for someone to pass on
/// another way. Like an emailed link, it replaces any earlier one.
///
/// `None` when a link was made less than a minute ago: the framework won't replace it so soon.
pub async fn create_reset_link(
    passwords: &Passwords<User>,
    user: &User,
    current_url: &str,
    domain: &str,
) -> laravel::Result<Option<String>> {
    let mut link = None;

    passwords
        .send_reset_link_with(&user.email, async |recipient, token| {
            link = Some(reset_url(current_url, domain, &recipient.email, &token));
            Ok(())
        })
        .await?;

    Ok(link)
}

/// What to say when [`create_reset_link`] makes none.
pub fn too_soon(user: &User) -> String {
    format!(
        "A link for {} was made less than a minute ago. Wait a moment, then try again.",
        user.name
    )
}

fn reset_url(current_url: &str, domain: &str, email: &str, token: &str) -> String {
    let path = format!(
        "{}?email={}",
        reset_password_page::path(token),
        urlencoding::encode(email)
    );

    url_on(current_url, domain, &path)
}
