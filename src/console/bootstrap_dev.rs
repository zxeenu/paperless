use crate::models::User;
use laravel::Result;
use laravel::console::{Console, command};

/// Create a development user. jamison.fadel@example.org
#[command("bootstrap_dev")]
async fn bootstrap_dev(console: &mut Console) -> Result<()> {
    let user = User::factory().create().await?;

    console.info(format!(
        "Development user created: ID={}, email={}",
        user.id, user.email
    ));

    Ok(())
}
