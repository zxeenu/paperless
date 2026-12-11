use crate::text;
use laravel::console::{Console, command};
use laravel::model::create;

use crate::models::{Tenant, TenantUser, User, UserRole};

/// Create an account and add it to an organization as a member with no roles. An existing account
/// is only added to the organization, keeping its password.
#[command("user:create")]
async fn user_create(
    /// The person's email address.
    email: String,
    /// Their name.
    #[arg(long)]
    name: String,
    /// The organization they join, by slug.
    #[arg(long)]
    tenant: String,
    /// Their password. Without it a random one is printed once.
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();
    let Some(tenant) = Tenant::query().filter(Tenant::slug.eq(tenant.trim())).first().await? else {
        console.error(format!("No organization has the slug `{tenant}`."));
        return Ok(1);
    };

    let user = match User::query().filter(User::email.eq(&email)).first().await? {
        Some(user) => {
            console.info(format!("{email} already has an account."));
            user
        }
        None => {
            let chosen = password.is_some();
            let password = password.unwrap_or_else(|| laravel::str::random(24));
            let user = create!(User {
                name: text::clean_line(&name),
                email: email.clone(),
                email_verified_at: laravel::now().timestamp(),
                role: UserRole::Customer,
                password: password.clone(),
            })
            .await?;
            console.success(format!("Created {email}."));
            if !chosen {
                console.line(format!("Password, shown only once: {password}"));
            }
            user
        }
    };

    if !TenantUser::is_member(tenant.id, user.id).await? {
        create!(TenantUser {
            tenant_id: tenant.id,
            user_id: user.id,
            role: "customer".to_string(),
        })
        .await?;
        console.success(format!("{email} is now a member of {}.", tenant.name));
    }

    Ok(0)
}
