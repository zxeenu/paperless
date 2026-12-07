use laravel::db::seeder;
use laravel::model::{create, row};

use crate::models::{Permission, PermissionName, Role, Tenant, TenantPermission, User, UserRole};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    permissions().await?;

    // User::factory().count(10).create().await?;

    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    Ok(())
}

/// Adds every [`PermissionName`] to the `permissions` table, gives every tenant an Admin role that
/// grants all of them, and assigns that role to every platform admin. A tenant whose allowed
/// permissions were never set is allowed all of them; after that, platform admins choose. Safe to
/// run again after adding permissions or platform admins: existing rows are left alone.
#[seeder]
pub async fn permissions() -> laravel::Result<()> {
    let now = laravel::now();
    let rows = PermissionName::ALL.map(|name| {
        row!(Permission {
            name,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
    });

    Permission::upsert(rows, [Permission::name], [Permission::name]).await?;

    let platform_admins = User::query()
        .filter(User::role.eq(UserRole::PlatformAdmin))
        .pluck(User::id)
        .await?;

    for tenant_id in Tenant::query().pluck(Tenant::id).await? {
        let configured = TenantPermission::query()
            .filter(TenantPermission::tenant_id.eq(tenant_id))
            .exists()
            .await?;
        if !configured {
            TenantPermission::sync(tenant_id, &PermissionName::ALL, None).await?;
        }

        let admin = Role::ensure_admin(tenant_id).await?;

        for &user_id in &platform_admins {
            admin.ensure_assigned(user_id).await?;
        }
    }

    Ok(())
}
