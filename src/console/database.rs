use std::env;

use laravel::console::{Console, command};
use laravel::process::{OutputKind, Process};

use crate::database_roles::{self, Login};

/// Migrate, seed the permissions and refresh the app role's grants, all as the owner role
/// (`DATABASE_OWNER_URL`), then check the grants. What every deploy, restore and local setup runs
/// in place of `migrate`; production runs it in the `migrate` service before the app starts.
#[command("db:deploy")]
async fn db_deploy(
    /// Drop every table first (`migrate:fresh`). Refused in production.
    #[arg(long)]
    fresh: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if fresh && laravel::config().app.env.is_production() {
        console.error("`db:deploy --fresh` drops every table; production refuses it.");
        return Ok(1);
    }
    let owner = Login::owner()?;
    let app = Login::app()?;

    let migrate: &[&str] = if fresh {
        &["migrate:fresh", "--force"]
    } else {
        &["migrate", "--force"]
    };
    for step in [migrate, &["db:seed", "permissions", "--force"]] {
        run_as(&owner, step, console).await?;
    }

    console.info("Granting the app role its privileges...");
    let connection = owner.connect().await?;
    database_roles::apply(&connection, &app).await?;

    report(&database_roles::check(&connection, &app).await?, &app, console)
}

/// Create or refresh the app role (`DATABASE_URL`) and give it exactly the privileges it should
/// have on every table, as the owner role. `--check` only reports what differs.
#[command("db:grants")]
async fn db_grants(
    /// Change nothing; exit with 1 if anything differs.
    #[arg(long)]
    check: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let owner = Login::owner()?;
    let app = Login::app()?;
    let connection = owner.connect().await?;

    if !check {
        database_roles::apply(&connection, &app).await?;
    }

    report(&database_roles::check(&connection, &app).await?, &app, console)
}

/// Hand the database and everything in it to the owner role (`DATABASE_OWNER_URL`), creating the
/// role if it's missing, as the superuser (`DATABASE_SUPERUSER_URL`). Once for a database made
/// before the roles existed, and after every restore. Then run `db:deploy`.
#[command("db:roles")]
async fn db_roles(console: &mut Console) -> laravel::Result<u8> {
    let superuser = Login::superuser()?;
    let owner = Login::owner()?;
    if superuser.database != owner.database {
        console.error("DATABASE_SUPERUSER_URL and DATABASE_OWNER_URL must name the same database.");
        return Ok(1);
    }

    database_roles::hand_to_owner(&superuser.connect().await?, &owner).await?;
    console.success(format!(
        "{} now owns {} and everything in it. Run `db:deploy` next.",
        owner.user, owner.database
    ));

    Ok(0)
}

fn report(problems: &[String], app: &Login, console: &mut Console) -> laravel::Result<u8> {
    if problems.is_empty() {
        console.success(format!("{}'s privileges are as they should be.", app.user));
        return Ok(0);
    }

    for problem in problems {
        console.error(problem.clone());
    }
    console.error("Run `db:grants` to put them right; see README \"Database roles\".");

    Ok(1)
}

/// Runs one of this binary's commands with `DATABASE_URL` set to `login`'s, so it connects as
/// that role.
async fn run_as(login: &Login, step: &[&str], console: &mut Console) -> laravel::Result<()> {
    console.info(format!("Running {} as {}...", step.join(" "), login.user));
    let binary = env::current_exe()?.to_string_lossy().into_owned();

    Process::new(std::iter::once(binary.as_str()).chain(step.iter().copied()))
        .env("DATABASE_URL", login.url.as_str())
        .forever()
        .quietly()
        .on_output(|output| match output.kind() {
            OutputKind::Stdout => print!("{}", output.text()),
            OutputKind::Stderr => eprint!("{}", output.text()),
        })
        .run()
        .await?
        .ensure_successful()?;

    Ok(())
}
