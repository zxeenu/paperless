use laravel::Application;
use laravel::config::Env;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
///
/// Tests run on SQLite unless `TEST_DATABASE_URL`, from the shell or `.env`, points them at another
/// database, such as `postgres://postgres:password@127.0.0.1:5432/paperless_test`.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    let (connection, url) = test_database();

    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("DB_CONNECTION", connection),
            ("DATABASE_URL", &url),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
            ("RUSTFS_WEBHOOK_TOKEN", "paperless-test-webhook-token"),
            ("AWS_BUCKET", "paperless-test"),
            ("FILESYSTEM_DISK", "s3"),
            ("PLATFORM_DOMAIN", "platform.paperless.test"),
            ("TRUSTED_EXTERNAL_DOMAINS", "paperless.test"),
        ])
        .refresh_database()
        .seed_once(crate::seeders::permissions)
}

fn test_database() -> (&'static str, String) {
    let Some(url) = Env::from_process().get::<String>("TEST_DATABASE_URL") else {
        return ("sqlite", "sqlite://storage/app/database.sqlite?mode=rwc".into());
    };

    let connection = match url.split_once("://").map(|(scheme, _)| scheme) {
        Some("postgres" | "postgresql") => "postgres",
        Some("sqlite") => "sqlite",
        _ => panic!("TEST_DATABASE_URL must be a postgres:// or sqlite:// URL, got {url}"),
    };

    (connection, url)
}

/// Allows the tenant to use `names`, on top of what it is allowed already.
pub async fn allow(
    tenant_id: laravel::db::sqlx::types::uuid::Uuid,
    names: &[crate::models::PermissionName],
) -> laravel::Result<()> {
    use crate::models::TenantPermission;

    let mut allowed = TenantPermission::allowed(tenant_id).await?;
    allowed.extend(
        names
            .iter()
            .filter(|name| !allowed.contains(name))
            .copied()
            .collect::<Vec<_>>(),
    );

    TenantPermission::sync(tenant_id, &allowed, None).await
}

/// Grants `user` the permission directly in the tenant, and allows the tenant to use it.
pub async fn grant(
    tenant_id: laravel::db::sqlx::types::uuid::Uuid,
    user: &crate::models::User,
    name: crate::models::PermissionName,
) -> laravel::Result<()> {
    use crate::models::{Permission, PermissionAssignment};

    allow(tenant_id, &[name]).await?;

    let permission = Permission::query()
        .filter(Permission::name.eq(name))
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(500, "Permissions are seeded for tests."))?;

    PermissionAssignment::factory()
        .for_tenant(tenant_id)
        .for_(PermissionAssignment::user, user)
        .for_(PermissionAssignment::permission, &permission)
        .create()
        .await?;

    Ok(())
}
