use crate::config::domains::Domains;
use crate::models::user_role::UserRole;
use crate::models::{tenant::Tenant, tenant_user::TenantUser, user::User};
use laravel::Result;
use laravel::console::{Console, command};
use laravel::model::create;
use laravel::str;

#[command("dev_setup")]
async fn bootstrap_dev(console: &mut Console) -> Result<()> {
    const ADMIN_EMAIL: &str = "admin@paperless.org";
    const TENANT_SLUG: &str = "paperless";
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
                .state(|user, _| {
                    user.email(ADMIN_EMAIL.to_string())
                        .role(UserRole::PlatformAdmin.as_str().to_string())
                })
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
            .role(UserRole::PlatformAdmin.as_str().to_string())
            .await?;

        console.info("Development admin promoted to platform admin.");
    }

    // Find or create the PAPERLESS tenant.
    let tenant = match Tenant::query().filter(Tenant::slug.eq(TENANT_SLUG)).first().await? {
        Some(tenant) => {
            console.info("PAPERLESS tenant already exists.");

            if tenant.domain != platform_domain {
                Tenant::query()
                    .filter(Tenant::id.eq(tenant.id))
                    .update()
                    .domain(platform_domain.clone())
                    .await?;

                console.info("PAPERLESS tenant domain updated.");
            }

            tenant
        }
        None => {
            let tenant = create!(Tenant {
                id: str::uuid(),
                name: "PAPERLESS".to_string(),
                slug: TENANT_SLUG.to_string(),
                domain: platform_domain.clone(),
            })
            .await?;

            console.info("PAPERLESS tenant created.");
            tenant
        }
    };

    // Ensure the admin belongs to PAPERLESS.
    match TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(admin.id))
        .first()
        .await?
    {
        Some(membership) => {
            if membership.role != UserRole::PlatformAdmin.as_str() {
                TenantUser::query()
                    .filter(TenantUser::id.eq(membership.id))
                    .update()
                    .role(UserRole::PlatformAdmin.as_str().to_string())
                    .await?;

                console.info("Development admin's tenant role updated.");
            } else {
                console.info("Development admin already belongs to PAPERLESS.");
            }
        }
        None => {
            create!(TenantUser {
                id: str::uuid(),
                tenant_id: tenant.id,
                user_id: admin.id,
                role: UserRole::PlatformAdmin.as_str().to_string(),
            })
            .await?;

            console.info("Development admin added to PAPERLESS.");
        }
    }

    // Create ten fresh customer users for PAPERLESS.
    console.info(format!("Creating {USERS_TO_CREATE} development users..."));

    for index in 1..=USERS_TO_CREATE {
        let user = User::factory().create().await?;

        create!(TenantUser {
            id: str::uuid(),
            tenant_id: tenant.id,
            user_id: user.id,
            role: UserRole::Customer.as_str().to_string(),
        })
        .await?;

        console.info(format!(
            "Created development user {index}/{USERS_TO_CREATE}: {}",
            user.email
        ));
    }

    console.info(format!(
        "Development environment ready: {} ({}) — {} ({})",
        admin.email, admin.id, tenant.name, tenant.domain
    ));

    Ok(())
}
