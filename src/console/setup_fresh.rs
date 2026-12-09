use std::env;

use laravel::console::{Console, command};
use laravel::process::{OutputKind, Process};

use crate::config::domains::Domains;

const DEV_ADMIN_EMAIL: &str = "admin@paperless.org";
const DEV_ADMIN_PASSWORD: &str = "password";
const DEMO_ADMIN_EMAIL: &str = "demo@paperless.org";
const DEMO_ADMIN_PASSWORD: &str = "password";

/// Migrate, provision, and seed a fresh development environment: sample organizations and users,
/// the dev admin, the demo admin the sign-in page fills in, and the features worth having locally.
#[command("setup:fresh:dev")]
async fn setup_fresh_dev(console: &mut Console) -> laravel::Result<u8> {
    if is_production() {
        console.error("`setup:fresh:dev` creates users with known passwords; use `setup:fresh:prod` in production.");
        return Ok(1);
    }

    let platform = laravel::config().section::<Domains>().platform.clone();
    let acme = format!("acme.{platform}");
    run_steps(
        console,
        &[
            &["dev:certs"],
            &["migrate"],
            &["setup"],
            &["db:seed", "permissions"],
            &[
                "platform:admin",
                DEV_ADMIN_EMAIL,
                "--name",
                "Development admin",
                "--password",
                DEV_ADMIN_PASSWORD,
            ],
            &[
                "organization:create",
                "PAPERLESS",
                "--slug",
                "paperless",
                "--domain",
                &platform,
                "--admin",
                DEV_ADMIN_EMAIL,
            ],
            &[
                "organization:create",
                "Acme",
                "--slug",
                "acme",
                "--domain",
                &acme,
                "--admin",
                DEV_ADMIN_EMAIL,
            ],
            &[
                "demo:admin",
                DEMO_ADMIN_EMAIL,
                "--tenant",
                "paperless",
                "--password",
                DEMO_ADMIN_PASSWORD,
            ],
            &["demo:users", "--tenant", "paperless", "--count", "10"],
            &["demo:users", "--tenant", "acme", "--count", "10"],
            &["settings:defaults", "--tenants"],
            &["feature:enable", "registration"],
            &["feature:enable", "telegram"],
            &["feature:enable", "ops_telegram"],
            &["feature:enable", "telegram_server_name"],
            &["settings:set", "telegram_server_name", "testing"],
        ],
    )
    .await?;
    console.success(format!(
        "Development environment ready. Sign in as {DEV_ADMIN_EMAIL} / {DEV_ADMIN_PASSWORD} (platform admin), or {DEMO_ADMIN_EMAIL} / {DEMO_ADMIN_PASSWORD} (PAPERLESS's Admin, filled in on the sign-in page)."
    ));

    Ok(0)
}

/// Set up a new server: migrations, storage, default settings, and its first platform admin.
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
            &["migrate", "--force"],
            &["setup"],
            &["settings:defaults"],
            &["settings:set", "telegram_server_name", ""],
            &["platform:admin", &email, "--name", &name],
            &["db:seed", "permissions", "--force"],
            &["feature:list"],
        ],
    )
    .await?;
    console.success(
        "Server ready. Switch features on under Features in the platform admin area, or with `feature:enable`.",
    );

    Ok(0)
}

fn is_production() -> bool {
    laravel::config().app.env.to_string() == "production"
}

/// Runs each command in turn through this binary, stopping at the first failure.
async fn run_steps(console: &mut Console, steps: &[&[&str]]) -> laravel::Result<()> {
    let binary = env::current_exe()?.to_string_lossy().into_owned();

    for step in steps {
        console.info(format!("Running {}...", step.join(" ")));

        Process::new(std::iter::once(binary.as_str()).chain(step.iter().copied()))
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
