use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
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
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite://storage/app/database.sqlite?mode=rwc"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
            ("RUSTFS_WEBHOOK_TOKEN", "paperless-test-webhook-token"),
            ("AWS_BUCKET", "paperless-test"),
            ("FILESYSTEM_DISK", "s3"),
            ("PLATFORM_DOMAIN", "platform.paperless.test"),
            ("TRUSTED_EXTERNAL_DOMAINS", "paperless.test"),
        ])
        .refresh_database()
}
