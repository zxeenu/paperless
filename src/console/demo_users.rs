use laravel::console::{Console, command};
use laravel::hash::{self, PasswordHash};
use laravel::model::create;
use laravel::str;
use serde_json::json;

use crate::config::domains::Domains;
use crate::features;
use crate::models::{DynamicPlatformConfig, PlatformConfigKey, Role, Tenant, TenantUser, User, UserRole};

/// Creates the demo account the platform domain's sign-in page fills in: the organization's Admin
/// (not a platform admin), its password saved in the prefilled sign-in settings, with Prefilled
/// sign-in switched on.
///
/// Runs in any environment, staging included. Anyone who opens the platform's sign-in page sees
/// the account's password.
#[command("demo:admin")]
async fn demo_admin_command(
    /// The demo account's email address. Created if no one has it.
    email: String,
    /// The organization it administers, by slug. It must be the one on the platform domain, the
    /// only place the sign-in page is filled in.
    #[arg(long)]
    tenant: String,
    /// Its password, set on every run. Without it the account gets a random one, kept by later
    /// runs.
    #[arg(long)]
    password: Option<String>,
    /// Its name, for a new account.
    #[arg(long, default_value = "Demo admin")]
    name: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(tenant) = organization(console, &tenant).await? else {
        return Ok(1);
    };
    let platform = laravel::config().section::<Domains>().platform.clone();
    if !tenant.domain.eq_ignore_ascii_case(&platform) {
        console.error(format!(
            "{} is at {}, but only the platform domain ({platform}) fills in its sign-in page. Use the organization on the platform domain, or `demo:users` for sample members.",
            tenant.name, tenant.domain
        ));
        return Ok(1);
    }

    let email = email.trim().to_lowercase();
    // The sign-in page shows the password to anyone, so it must never open a platform admin.
    let existing = User::query().filter(User::email.eq(&email)).first().await?;
    if existing.is_some_and(|user| user.role == UserRole::PlatformAdmin) {
        console.error(format!(
            "{email} is a platform admin. The sign-in page shows the demo password to anyone, so use an account of its own."
        ));
        return Ok(1);
    }

    let demo = demo_admin(console, &tenant, &email, &name).await?;
    prefill_sign_in(console, &demo, password.as_deref()).await?;

    Ok(0)
}

/// Adds sample members, with made-up names and emails, to any organization.
#[command("demo:users")]
async fn demo_users(
    /// The organization they join, by slug.
    #[arg(long)]
    tenant: String,
    /// How many to add.
    #[arg(long, default_value_t = 10)]
    count: usize,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(tenant) = organization(console, &tenant).await? else {
        return Ok(1);
    };

    for index in 1..=count {
        let user = User::factory().without_two_factor().create().await?;
        join(&tenant, &user).await?;
        console.info(format!(
            "Added sample member {index}/{count} to {}: {}",
            tenant.name, user.email
        ));
    }

    Ok(0)
}

async fn organization(console: &mut Console, slug: &str) -> laravel::Result<Option<Tenant>> {
    let tenant = Tenant::query().filter(Tenant::slug.eq(slug)).first().await?;
    if tenant.is_none() {
        console.error(format!("No organization has the slug `{slug}`."));
    }

    Ok(tenant)
}

/// The demo account, created if it's missing, holding the organization's Admin role.
async fn demo_admin(console: &mut Console, tenant: &Tenant, email: &str, name: &str) -> laravel::Result<User> {
    let user = match User::query().filter(User::email.eq(email)).first().await? {
        Some(user) => user,
        None => {
            let user = create!(User {
                name: name.to_string(),
                email: email.to_string(),
                email_verified_at: laravel::now().timestamp(),
                role: UserRole::Customer,
                password: laravel::str::random(64),
            })
            .await?;
            console.info(format!("Demo account {email} created."));
            user
        }
    };

    join(tenant, &user).await?;
    // `db:seed permissions` fills in the Admin role's permissions if the organization has none yet.
    Role::ensure_admin(tenant.id).await?.ensure_assigned(user.id).await?;

    Ok(user)
}

/// Points the prefilled sign-in at the demo account and switches it on. A given `password` is
/// always set; without one, the account keeps its password once the settings name it, and
/// otherwise gets a random one.
async fn prefill_sign_in(console: &mut Console, demo: &User, password: Option<&str>) -> laravel::Result<()> {
    let prefilled = DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillEmail).await?;
    let stored = DynamicPlatformConfig::text(PlatformConfigKey::SignInPrefillPassword).await?;
    let new_password = match password {
        Some(password) => Some(password.to_string()),
        None if prefilled.as_deref() != Some(demo.email.as_str()) || stored.is_none() => Some(laravel::str::random(24)),
        None => None,
    };

    if let Some(password) = new_password {
        User::query()
            .filter(User::id.eq(demo.id))
            .update()
            .password(PasswordHash::from(hash::make(&password).await?.into_string().as_str()))
            .await?;
        DynamicPlatformConfig::set(PlatformConfigKey::SignInPrefillEmail, json!(demo.email), None).await?;
        DynamicPlatformConfig::set(PlatformConfigKey::SignInPrefillPassword, json!(password), None).await?;
        console.info(format!(
            "The platform's sign-in page now fills in {} and its password.",
            demo.email
        ));
    }

    if !laravel::feature::active(features::sign_in_prefill).await? {
        let flag = laravel::feature::find("sign_in_prefill").expect("`sign_in_prefill` is defined");
        features::switch(flag, None, true, None).await?;
        console.info("Prefilled sign-in switched on.");
    }

    Ok(())
}

async fn join(tenant: &Tenant, user: &User) -> laravel::Result<()> {
    if !TenantUser::is_member(tenant.id, user.id).await? {
        create!(TenantUser {
            id: str::uuid(),
            tenant_id: tenant.id,
            user_id: user.id,
            role: "customer".to_string(),
        })
        .await?;
    }

    Ok(())
}
