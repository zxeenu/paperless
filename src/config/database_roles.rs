use laravel::config::Section;

/// Who connects to PostgreSQL for what. The app, queue, scheduler and Reverb use `DATABASE_URL`, the
/// app role, which can only read and write rows; migrations, seeders and grants run as the owner
/// role (`db:deploy`); and `db:roles` uses the superuser once, to hand the database to the owner.
/// See README "Database roles".
#[derive(Clone, Section)]
pub struct DatabaseRoles {
    /// The app role's login, which `db:grants` creates and gives its password.
    #[env("DATABASE_URL")]
    pub app_url: Option<String>,

    /// The owner role's login: it owns every table and runs `db:deploy`.
    #[env("DATABASE_OWNER_URL")]
    pub owner_url: Option<String>,

    /// The superuser's login, only for `db:roles`. Leave it out of the app's environment.
    #[env("DATABASE_SUPERUSER_URL")]
    pub superuser_url: Option<String>,
}
