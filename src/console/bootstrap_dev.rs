use crate::models::{tenant::Tenant, tenant_user::TenantUser, user::User};
use laravel::Result;
use laravel::console::{Console, command};
use laravel::model::create;
use laravel::str;

/// Create a development admin and ensure the PAPERLESS tenant exists.
#[command("bootstrap_dev")]
async fn bootstrap_dev(console: &mut Console) -> Result<()> {
    const ADMIN_EMAIL: &str = "admin@paperless.org";
    const TENANT_SLUG: &str = "paperless";
    const TENANT_DOMAIN: &str = "localhost";

    // Find or create the development admin.
    let admin = match User::query().filter(User::email.eq(ADMIN_EMAIL)).first().await? {
        Some(user) => {
            console.info("Development admin already exists.");
            user
        }
        None => {
            let user = User::factory()
                .state(|user, _| user.email(ADMIN_EMAIL.to_string()))
                .create()
                .await?;
            console.info("Development admin created.");
            user
        }
    };

    // Find or create the PAPERLESS tenant.
    let tenant = match Tenant::query().filter(Tenant::slug.eq(TENANT_SLUG)).first().await? {
        Some(tenant) => {
            console.info("PAPERLESS tenant already exists.");
            tenant
        }
        None => {
            let tenant = create!(Tenant {
                id: str::uuid(),
                name: "PAPERLESS".to_string(),
                slug: TENANT_SLUG.to_string(),
                domain: TENANT_DOMAIN.to_string(),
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
        Some(_) => {
            console.info("Development admin already belongs to PAPERLESS.");
        }
        None => {
            create!(TenantUser {
                id: str::uuid(),
                tenant_id: tenant.id,
                user_id: admin.id,
                role: "admin".to_string(),
            })
            .await?;

            console.info("Development admin added to PAPERLESS.");
        }
    }

    console.info(format!(
        "Development environment ready: {} ({}) — {}",
        admin.email, admin.id, tenant.name
    ));

    Ok(())
}
