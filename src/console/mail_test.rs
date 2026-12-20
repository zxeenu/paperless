use laravel::console::{Console, command};
use laravel::mail::{self, Address};

use crate::notifications::NotificationEmail;

/// Mailers that never reach a real inbox.
pub(crate) const LOCAL_MAILERS: [&str; 2] = ["log", "mailpit"];

/// Send a test email through the configured mailer, right away rather than queued.
#[command("mail:test")]
async fn mail_test(
    /// Who gets the test email.
    to: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config();
    let mailer = config.mail.default.clone();

    console.info(format!(
        "Sending through the `{mailer}` mailer, from {}.",
        config.mail.from.email()
    ));
    if LOCAL_MAILERS.contains(&mailer.as_str()) {
        console.warn(format!(
            "`{mailer}` doesn't deliver to real inboxes. Set MAIL_MAILER to `resend` or `ses` for that."
        ));
    }

    mail::to(Address::new(to.clone()))
        .send(NotificationEmail {
            language: crate::i18n::ENGLISH.to_string(),
            subject: "Paperless test email".to_string(),
            body: format!("If you can read this, {} can send email.", config.app.name),
            url: Some(config.app.url.clone()),
            organization: config.app.name.clone(),
        })
        .await?;

    console.success(format!("Sent to {to}."));

    Ok(0)
}
