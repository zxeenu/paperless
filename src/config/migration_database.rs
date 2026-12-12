use laravel::config::Section;

/// Who migrations log in as locally: `migration_user`, which owns every table, while the app runs
/// as `app_user` (`DATABASE_URL`). `setup:fresh:dev` migrates with it, and `scripts/migrate.sh`
/// runs any command with it. Production passes it from `infra/production/database/.env` instead.
#[derive(Clone, Section)]
pub struct MigrationDatabase {
    #[env("MIGRATION_DATABASE_URL")]
    pub url: Option<String>,
}
