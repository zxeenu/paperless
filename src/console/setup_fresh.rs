use std::env;

use laravel::console::{Console, command};
use laravel::process::{OutputKind, Process};

use crate::config::domains::Domains;
use crate::config::migration_database::MigrationDatabase;

/// Every development account's password.
const DEV_PASSWORD: &str = "password";
const PLATFORM_ADMIN: &str = "platform.admin@eggbase.net";
const ADMIN: &str = "admin@eggbase.net";
const ACME_ADMIN: &str = "admin@acme.localhost";
const USER: &str = "user@eggbase.net";
const DEMO_USER: &str = "demo.user@eggbase.net";
/// Filled in on the platform domain's sign-in page.
const DEMO_ADMIN: &str = "demo.admin@eggbase.net";
/// What sample members' emails end in, in each organization.
const EGGBASE_EMAIL_DOMAIN: &str = "eggbase.net";
const ACME_EMAIL_DOMAIN: &str = "acme.localhost";
/// Across the top of every page, so nobody mistakes this environment for a real one.
const DEV_BANNER: &str = "This is a demo environment. Please don't use it for real documents or personal data.";
/// A platform admin for demonstrating the platform pages.
const DEMO_PLATFORM_ADMIN: &str = "demo.platform.admin@eggbase.net";

/// Migrate, provision, and seed a fresh development environment, with a certificate for the seal: Eggbase on the platform domain
/// and Acme beside it, an account for each kind of person (all with the password `password`),
/// sample members, Eggbase and its members named in Dhivehi, and the features worth having
/// locally. Only the demo accounts are exempt from two-factor sign-in, so the others go through
/// setting it up and the code step.
#[command("setup:fresh:dev")]
async fn setup_fresh_dev(console: &mut Console) -> laravel::Result<u8> {
    if laravel::config().app.env.is_production() {
        console.error("`setup:fresh:dev` creates users with known passwords; use `setup:fresh:prod` in production.");
        return Ok(1);
    }

    let platform = laravel::config().section::<Domains>().platform.clone();
    let acme = format!("acme.{platform}");
    let exempt = [DEMO_USER, DEMO_ADMIN, DEMO_PLATFORM_ADMIN].join(", ");
    run_steps(console, &[&["dev:certs"], &["seal:generate"]], None).await?;
    // As migration_user when it's set up: it owns the tables, so it can grant app_user its share.
    let migration_url = laravel::config().section::<MigrationDatabase>().url.clone();
    run_steps(
        console,
        &[&["migrate"], &["db:grants"], &["db:seed", "permissions"]],
        migration_url.as_deref().filter(|url| !url.is_empty()),
    )
    .await?;
    run_steps(
        console,
        &[
            &["setup"],
            &[
                "platform:admin",
                PLATFORM_ADMIN,
                "--name",
                "Platform admin",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "platform:admin",
                DEMO_PLATFORM_ADMIN,
                "--name",
                "Demo platform admin",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "organization:create",
                "Eggbase",
                "--slug",
                "eggbase",
                "--domain",
                &platform,
                "--admin",
                PLATFORM_ADMIN,
                "--timezone",
                "Indian/Maldives",
            ],
            &[
                "organization:create",
                "Acme",
                "--slug",
                "acme",
                "--domain",
                &acme,
                "--timezone",
                "Indian/Maldives",
            ],
            &[
                "user:create",
                ACME_ADMIN,
                "--name",
                "Acme admin",
                "--tenant",
                "acme",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "organization:create",
                "Acme",
                "--slug",
                "acme",
                "--domain",
                &acme,
                "--admin",
                ACME_ADMIN,
            ],
            &[
                "user:create",
                ADMIN,
                "--name",
                "Admin",
                "--tenant",
                "eggbase",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "organization:create",
                "Eggbase",
                "--slug",
                "eggbase",
                "--domain",
                &platform,
                "--admin",
                ADMIN,
            ],
            &[
                "organization:create",
                "Eggbase",
                "--slug",
                "eggbase",
                "--domain",
                &platform,
                "--admin",
                DEMO_PLATFORM_ADMIN,
            ],
            &[
                "user:create",
                USER,
                "--name",
                "User",
                "--tenant",
                "eggbase",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "user:create",
                DEMO_USER,
                "--name",
                "Demo user",
                "--tenant",
                "eggbase",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "demo:admin",
                DEMO_ADMIN,
                "--tenant",
                "eggbase",
                "--password",
                DEV_PASSWORD,
            ],
            &[
                "demo:users",
                "--tenant",
                "eggbase",
                "--count",
                "10",
                "--email-domain",
                EGGBASE_EMAIL_DOMAIN,
            ],
            &["demo:names", "--tenant", "eggbase", "--name", "އެގްބޭސް"],
            &[
                "demo:users",
                "--tenant",
                "acme",
                "--count",
                "10",
                "--email-domain",
                ACME_EMAIL_DOMAIN,
            ],
            &["settings:defaults"],
            &["settings:set", "two_factor_exempt_emails", &exempt],
            &["feature:enable", "registration"],
            &["feature:enable", "billing"],
            &["organization:plan", "eggbase", "Unlimited"],
            &["feature:enable", "telegram"],
            &["feature:enable", "ops_telegram"],
            &["feature:enable", "telegram_server_name"],
            &["settings:set", "telegram_server_name", "testing"],
            &["settings:set", "banner", DEV_BANNER],
        ],
        None,
    )
    .await?;
    console.success(format!(
        "Development environment ready. Every account below signs in with `{DEV_PASSWORD}`:\n  {PLATFORM_ADMIN} (platform admin; sets up two-factor at first sign-in)\n  {ADMIN} (Eggbase's Admin; sets up two-factor at first sign-in)\n  {ACME_ADMIN} (Acme's Admin; sets up two-factor at first sign-in)\n  {USER} (an Eggbase member; two-factor optional)\n  {DEMO_USER} (an Eggbase member; exempt from two-factor)\n  {DEMO_ADMIN} (Eggbase's Admin, filled in on the sign-in page; exempt from two-factor)\n  {DEMO_PLATFORM_ADMIN} (platform admin and Eggbase's Admin; exempt from two-factor)"
    ));

    Ok(0)
}

/// Set up a new server: storage, the seal's certificate and key, default settings, and its first platform admin. Migrations
/// are already done: deploy.sh runs them as the migration user, which the app can't change tables as.
/// Every feature stays as it is, off on a new server, so a second run undoes no one's choices.
#[command("setup:fresh:prod")]
async fn setup_fresh_prod(
    /// The first platform admin's email address.
    email: String,
    /// The admin's name.
    #[arg(long, default_value = "Platform admin")]
    name: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    run_steps(
        console,
        &[
            &["setup"],
            &["seal:generate"],
            &["settings:defaults"],
            &["settings:set", "telegram_server_name", ""],
            &["platform:admin", &email, "--name", &name],
            &["db:seed", "permissions", "--force"],
            &["feature:list"],
        ],
        None,
    )
    .await?;
    console.success(
        "Server ready. Switch features on under Features in the platform admin area, or with `feature:enable`.",
    );

    Ok(0)
}

/// Runs each command in turn through this binary, stopping at the first failure, logging in to
/// the database as `database_url` instead of `DATABASE_URL` when one is given.
async fn run_steps(console: &mut Console, steps: &[&[&str]], database_url: Option<&str>) -> laravel::Result<()> {
    // Only to run this same binary again; whoever can replace it already runs code here.
    // nosemgrep: rust.lang.security.current-exe.current-exe
    let binary = env::current_exe()?.to_string_lossy().into_owned();

    for step in steps {
        console.info(format!("Running {}...", step.join(" ")));

        let mut process = Process::new(std::iter::once(binary.as_str()).chain(step.iter().copied()));
        if let Some(url) = database_url {
            process = process.env("DATABASE_URL", url);
        }
        process
            .forever()
            .quietly()
            .on_output(|output| match output.kind() {
                OutputKind::Stdout => print!("{}", output.text()),
                OutputKind::Stderr => eprint!("{}", output.text()),
            })
            .run()
            .await?
            .ensure_successful()?;
    }

    Ok(())
}
