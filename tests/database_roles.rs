//! The database roles (README "Database roles"). The PostgreSQL test runs `db:roles` and
//! `db:deploy` against a scratch database of its own, then checks what the app role may do; on
//! SQLite it's skipped.

use std::time::{SystemTime, UNIX_EPOCH};

use app::database_roles::Login;
use laravel::db::sqlx::{self, AssertSqlSafe, PgPool};

#[laravel::test]
fn logins_are_read_from_postgres_urls() {
    let login = Login::parse(
        "DATABASE_URL",
        "postgres://paperless_app:it%27s%20secret@db:5432/paperless",
    )
    .unwrap();
    assert_eq!(login.user, "paperless_app");
    assert_eq!(login.password, "it's secret");
    assert_eq!(login.database, "paperless");

    for url in [
        "sqlite://paperless.db",
        "postgres://paperless_app@db/paperless",
        "postgres://Paperless:secret@db/paperless",
        "postgres://app;drop:secret@db/paperless",
        "postgres://paperless_app:secret@db/paper-less",
    ] {
        assert!(Login::parse("DATABASE_URL", url).is_err(), "{url} should be refused");
    }
}

#[laravel::test]
async fn the_app_role_reads_and_writes_rows_but_never_changes_tables() -> laravel::Result<()> {
    let Some(server) = std::env::var("TEST_DATABASE_URL")
        .ok()
        .filter(|url| url.starts_with("postgres"))
    else {
        eprintln!("Skipped: TEST_DATABASE_URL isn't a PostgreSQL database.");
        return Ok(());
    };

    let suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() % 1_000_000_000;
    let database = format!("roles_{suffix}");
    let (owner, app) = (format!("roles_owner_{suffix}"), format!("roles_app_{suffix}"));
    let superuser_url = with_login(&server, None, &database);
    let owner_url = with_login(&server, Some((&owner, "owner-secret")), &database);
    let app_url = with_login(&server, Some((&app, "app-secret")), &database);

    let superuser = PgPool::connect(&with_login(&server, None, "postgres")).await?;
    run(&superuser, &format!("CREATE DATABASE {database}")).await;

    let roles = command(
        &["db:roles"],
        &[
            ("DATABASE_SUPERUSER_URL", &superuser_url),
            ("DATABASE_OWNER_URL", &owner_url),
        ],
    )
    .await;
    let deploy = command(
        &["db:deploy"],
        &[("DATABASE_URL", &app_url), ("DATABASE_OWNER_URL", &owner_url)],
    )
    .await;

    let as_app = PgPool::connect(&app_url).await?;
    let mut refused = Vec::new();
    for statement in [
        "DROP TABLE users",
        "ALTER TABLE users ADD COLUMN extra integer",
        "CREATE TABLE extra (id integer)",
        "TRUNCATE jobs",
        "DELETE FROM documents",
        "UPDATE user_logs SET id = id",
        "DELETE FROM user_logs",
        "ALTER TABLE user_logs DISABLE TRIGGER ALL",
        "SELECT * FROM migrations",
    ] {
        if sqlx::query(AssertSqlSafe(statement)).execute(&as_app).await.is_err() {
            refused.push(statement);
        }
    }
    let mut failed = Vec::new();
    for statement in [
        "SELECT count(*) FROM users",
        "UPDATE documents SET size_bytes = size_bytes",
        "DELETE FROM jobs",
        "DELETE FROM group_members",
    ] {
        if let Err(error) = sqlx::query(AssertSqlSafe(statement)).execute(&as_app).await {
            failed.push(format!("{statement}: {error}"));
        }
    }
    let timeout: String = sqlx::query_scalar("SHOW statement_timeout").fetch_one(&as_app).await?;
    as_app.close().await;

    let as_owner = PgPool::connect(&owner_url).await?;
    run(&as_owner, &format!("GRANT TRUNCATE ON users TO {app}")).await;
    as_owner.close().await;
    let drifted = command(
        &["db:grants", "--check"],
        &[("DATABASE_URL", &app_url), ("DATABASE_OWNER_URL", &owner_url)],
    )
    .await;
    let regranted = command(
        &["db:grants"],
        &[("DATABASE_URL", &app_url), ("DATABASE_OWNER_URL", &owner_url)],
    )
    .await;

    run(&superuser, &format!("DROP DATABASE {database} WITH (FORCE)")).await;
    run(&superuser, &format!("DROP ROLE IF EXISTS {app}")).await;
    run(&superuser, &format!("DROP ROLE IF EXISTS {owner}")).await;

    assert!(roles.0, "db:roles failed:\n{}", roles.1);
    assert!(deploy.0, "db:deploy failed:\n{}", deploy.1);
    assert!(deploy.1.contains("privileges are as they should be"), "{}", deploy.1);
    assert_eq!(
        refused.len(),
        9,
        "the app role was allowed more than it should be; refused only {refused:?}"
    );
    assert!(failed.is_empty(), "the app role was refused what it needs: {failed:?}");
    assert_eq!(timeout, "30s");
    assert!(!drifted.0, "db:grants --check missed an extra privilege");
    assert!(
        drifted.1.contains(&format!("{app} has TRUNCATE on users")),
        "{}",
        drifted.1
    );
    assert!(regranted.0, "db:grants didn't put it right:\n{}", regranted.1);

    Ok(())
}

/// `server` with its login replaced (or kept, for `None`) and pointing at `database`.
fn with_login(server: &str, login: Option<(&str, &str)>, database: &str) -> String {
    let mut url = url::Url::parse(server).unwrap();
    if let Some((user, password)) = login {
        url.set_username(user).unwrap();
        url.set_password(Some(password)).unwrap();
    }
    url.set_path(database);
    url.to_string()
}

async fn run(pool: &PgPool, statement: &str) {
    sqlx::query(AssertSqlSafe(statement.to_owned()))
        .execute(pool)
        .await
        .unwrap_or_else(|error| panic!("{statement}: {error}"));
}

/// Runs the app binary with only what it needs to start, away from any `.env`. Whether it
/// succeeded, and what it printed.
async fn command(args: &[&str], database: &[(&str, &str)]) -> (bool, String) {
    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_paperless"))
        .args(args)
        .env_clear()
        .current_dir(std::env::temp_dir())
        .envs([
            ("APP_ENV", "testing"),
            ("DB_CONNECTION", "postgres"),
            ("PLATFORM_DOMAIN", "platform.paperless.test"),
            ("TRUSTED_EXTERNAL_DOMAINS", "paperless.test"),
            ("AWS_BUCKET", "paperless-test"),
            ("RUSTFS_WEBHOOK_TOKEN", "paperless-test-webhook-token-of-32-chars"),
            ("OTEL_SDK_DISABLED", "true"),
        ])
        .envs(database.iter().copied())
        .output()
        .await
        .expect("the app binary runs");

    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}
