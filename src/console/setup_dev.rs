use crate::config::domains::Domains;
use crate::models::{Tenant, TenantUser, User, UserRole};
use laravel::Result;
use laravel::console::{Console, command};
use laravel::model::create;
use laravel::str;

#[command("setup_dev")]
async fn setup_dev(console: &mut Console) -> Result<()> {
    const ADMIN_EMAIL: &str = "admin@paperless.org";
    const TENANT_SLUG: &str = "paperless";
    const SECOND_TENANT_SLUG: &str = "acme";
    const USERS_TO_CREATE: usize = 10;

    let platform_domain = laravel::config().section::<Domains>().platform.clone();

    // Find or create the development admin.
    let admin = match User::query().filter(User::email.eq(ADMIN_EMAIL)).first().await? {
        Some(user) => {
            console.info("Development admin already exists.");
            user
        }
        None => {
            let user = User::factory()
                .state(|user, _| user.email(ADMIN_EMAIL.to_string()).role(UserRole::PlatformAdmin))
                .create()
                .await?;

            console.info("Development admin created.");
            user
        }
    };

    // Ensure the admin has the platform admin role.
    if !admin.is_platform_admin() {
        User::query()
            .filter(User::id.eq(admin.id))
            .update()
            .role(UserRole::PlatformAdmin)
            .await?;

        console.info("Development admin promoted to platform admin.");
    }

    let tenant = find_or_create_tenant(console, "PAPERLESS", TENANT_SLUG, &platform_domain).await?;
    ensure_platform_admin_membership(console, &tenant, &admin).await?;

    // A second organization on a subdomain, to try host-based tenancy across organizations.
    let acme_domain = format!("{SECOND_TENANT_SLUG}.{platform_domain}");
    let acme = find_or_create_tenant(console, "Acme", SECOND_TENANT_SLUG, &acme_domain).await?;
    ensure_platform_admin_membership(console, &acme, &admin).await?;

    // Create ten fresh customer users for PAPERLESS.
    console.info(format!("Creating {USERS_TO_CREATE} development users..."));

    for index in 1..=USERS_TO_CREATE {
        let user = User::factory().create().await?;

        create!(TenantUser {
            id: str::uuid(),
            tenant_id: tenant.id,
            user_id: user.id,
            role: "customer".to_string(),
        })
        .await?;

        console.info(format!(
            "Created development user {index}/{USERS_TO_CREATE}: {}",
            user.email
        ));
    }

    console.info(format!(
        "Development environment ready: {} ({}) — {} (https://{}), {} (https://{})",
        admin.email, admin.id, tenant.name, tenant.domain, acme.name, acme.domain
    ));

    Ok(())
}

async fn find_or_create_tenant(console: &mut Console, name: &str, slug: &str, domain: &str) -> Result<Tenant> {
    match Tenant::query().filter(Tenant::slug.eq(slug)).first().await? {
        Some(tenant) if tenant.domain == domain => {
            console.info(format!("{name} tenant already exists."));
            Ok(tenant)
        }
        Some(tenant) => {
            Tenant::query()
                .filter(Tenant::id.eq(tenant.id))
                .update()
                .domain(domain.to_string())
                .await?;

            console.info(format!("{name} tenant domain updated to {domain}."));
            Ok(Tenant {
                domain: domain.to_string(),
                ..tenant
            })
        }
        None => {
            let tenant = create!(Tenant {
                id: str::uuid(),
                name: name.to_string(),
                slug: slug.to_string(),
                domain: domain.to_string(),
            })
            .await?;

            console.info(format!("{name} tenant created."));
            Ok(tenant)
        }
    }
}

async fn ensure_platform_admin_membership(console: &mut Console, tenant: &Tenant, admin: &User) -> Result<()> {
    match TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(admin.id))
        .first()
        .await?
    {
        Some(membership) if membership.role == "platform_admin" => {
            console.info(format!("Development admin already belongs to {}.", tenant.name));
        }
        Some(membership) => {
            TenantUser::query()
                .filter(TenantUser::id.eq(membership.id))
                .update()
                .role("platform_admin".to_string())
                .await?;

            console.info(format!("Development admin's role in {} updated.", tenant.name));
        }
        None => {
            create!(TenantUser {
                id: str::uuid(),
                tenant_id: tenant.id,
                user_id: admin.id,
                role: "platform_admin".to_string(),
            })
            .await?;

            console.info(format!("Development admin added to {}.", tenant.name));
        }
    }

    Ok(())
}
