use laravel::console::{Console, command};
use laravel::db;
use laravel::model::create;

use crate::models::{PermissionName, Role, Tenant, TenantPermission, TenantUser, User, UserRole};
use crate::text;

/// Creates an organization allowed every permission, with its Admin role held by every platform
/// admin and by `--admin`, who also becomes a member. Leaves an existing slug alone, apart from
/// making `--admin` its admin, so setup scripts can run it again. `--timezone` applies only when
/// it's created.
///
/// Needs the permissions from `db:seed permissions` first.
#[command("organization:create")]
async fn organization_create(
    /// The organization's name.
    name: String,
    /// Its slug, unique across the platform.
    #[arg(long)]
    slug: String,
    /// The host it's served at, such as `acme.example.com`.
    #[arg(long)]
    domain: String,
    /// The email of an existing user to make its admin.
    #[arg(long)]
    admin: Option<String>,
    /// Its timezone, an IANA name such as `Indian/Maldives`. UTC when left out.
    #[arg(long, default_value = "UTC")]
    timezone: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let name = text::clean_line(&name);
    if name.is_empty() || name.chars().count() > 255 {
        console.error("The organization's name must be 1 to 255 characters.");
        return Ok(1);
    }
    let timezone = timezone.trim().to_string();
    if !Tenant::is_timezone(&timezone) {
        console.error(format!(
            "{timezone} isn't a timezone; use an IANA name such as Indian/Maldives."
        ));
        return Ok(1);
    }
    let slug = slug.trim().to_lowercase();
    let domain = domain.trim().to_lowercase();
    let admin = match admin.map(|email| email.trim().to_lowercase()) {
        Some(email) => match User::query().filter(User::email.eq(&email)).first().await? {
            Some(user) => Some(user),
            None => {
                console.error(format!("No user has the email {email}."));
                return Ok(1);
            }
        },
        None => None,
    };

    let tenant = match Tenant::query().filter(Tenant::slug.eq(&slug)).first().await? {
        Some(tenant) => {
            console.info(format!("{} already exists, at {}.", tenant.name, tenant.domain));
            tenant
        }
        None => {
            if Tenant::query().filter(Tenant::domain.eq(&domain)).exists().await? {
                console.error(format!("Another organization is already at {domain}."));
                return Ok(1);
            }

            let tenant = db::transaction(async |_| {
                let tenant = create!(Tenant {
                    name: name.clone(),
                    slug: slug.clone(),
                    domain: domain.clone(),
                    timezone: timezone.clone(),
                })
                .await?;
                TenantPermission::sync(tenant.id, &PermissionName::ALL, None).await?;
                let admin_role = Role::ensure_admin(tenant.id).await?;
                for user_id in User::query()
                    .filter(User::role.eq(UserRole::PlatformAdmin))
                    .pluck(User::id)
                    .await?
                {
                    admin_role.ensure_assigned(user_id).await?;
                }

                Ok(tenant)
            })
            .await?;
            console.success(format!("Created {} at {}.", tenant.name, tenant.domain));
            tenant
        }
    };

    if let Some(admin) = admin {
        if !TenantUser::is_member(tenant.id, admin.id).await? {
            create!(TenantUser {
                tenant_id: tenant.id,
                user_id: admin.id,
                role: "member",
            })
            .await?;
        }
        Role::ensure_admin(tenant.id).await?.ensure_assigned(admin.id).await?;
        console.info(format!("{} is an admin of {}.", admin.email, tenant.name));
    }

    Ok(0)
}
