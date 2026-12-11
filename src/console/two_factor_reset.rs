use laravel::console::{Console, command};

use crate::models::User;
use crate::two_factor;

/// Reset someone's two-factor sign-in on the server, for when they lost their app and their
/// recovery codes, platform admins included: turns it off, signs them out everywhere and emails
/// them. Check who they are first.
#[command("user:reset-two-factor")]
async fn reset_two_factor(
    /// The person's email address.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();
    let Some(mut user) = User::query().filter(User::email.eq(&email)).first().await? else {
        console.error(format!("No account uses {email}."));
        return Ok(1);
    };
    if !user.has_two_factor() {
        console.info(format!("Two-factor sign-in isn't on for {email}."));
        return Ok(0);
    }

    two_factor::reset(&mut user, "Paperless's operators", None).await?;
    console.success(format!(
        "{email}'s two-factor sign-in was reset and they were signed out. They'll set it up again at their next sign-in where it's required."
    ));

    Ok(0)
}
