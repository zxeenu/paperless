use laravel::mail::{self, Mailable};

use crate::models::{Tenant, User};

/// Tells someone, at the address they had, that the email they sign in with was changed.
#[derive(Mailable)]
#[mail(subject = "{subject}")]
pub struct EmailChangedEmail {
    /// The language of the page the change was made on.
    pub language: String,
    pub subject: String,
    pub name: String,
    pub new_email: String,
    /// Who changed it, as the person will read it.
    pub by: String,
    pub at: String,
}

/// Emails `user`'s current address that `by` is changing it to `new_email`, if it's different: with
/// the account's email, someone else can reset its password. Call it before saving the change, in
/// the same transaction.
pub async fn tell_old_address(
    user: &User,
    new_email: &str,
    by: String,
    tenant: Option<&Tenant>,
) -> laravel::Result<()> {
    if user.email.eq_ignore_ascii_case(new_email) {
        return Ok(());
    }

    let at = laravel::now().in_tz(&user.reads_times_in(tenant))?;
    mail::to(user)
        .queue(EmailChangedEmail {
            language: crate::i18n::current().to_string(),
            subject: crate::tr!("mail.emailChangedSubject"),
            name: user.name.clone(),
            new_email: new_email.to_string(),
            by,
            at: at.strftime("%Y-%m-%d %H:%M %Z").to_string(),
        })
        .await
}
