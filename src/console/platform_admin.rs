use crate::text;
use laravel::console::{Console, command};
use laravel::model::update;

use super::user_create::create_account;
use crate::models::{User, UserRole};

/// Create the first platform admin on a new server, or promote an existing user to one.
///
/// A new admin gets a random password, printed once. They should change it through
/// "Forgot password?" once email works.
#[command("platform:admin")]
async fn platform_admin(
    /// The admin's email address.
    email: String,
    /// The admin's name, for a new user.
    #[arg(long, default_value = "Platform admin")]
    name: String,
    /// The new admin's password, for development. Without it a random one is printed once.
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();
    let name = text::clean_line(&name);

    match User::query().filter(User::email.eq(&email)).first().await? {
        Some(user) if user.is_platform_admin() => {
            console.info(format!("{email} is already a platform admin."));
        }
        Some(mut user) => {
            update!(user {
                role: UserRole::PlatformAdmin
            })
            .await?;
            console.success(format!("{email} is now a platform admin."));
        }
        None => {
            let created = format!("Created platform admin {email}.");
            create_account(console, name, &email, UserRole::PlatformAdmin, password, created).await?;
        }
    }

    console.line("Run `db:seed permissions` to give platform admins the Admin role in every organization.");

    Ok(0)
}
