//! The PostgreSQL roles Paperless runs with. The owner role owns every table and runs migrations,
//! seeders and these grants (`db:deploy`); the app role, which the app, queue, scheduler and
//! Reverb connect as, owns nothing and may only read and write rows, so a SQL injection or a
//! leaked `DATABASE_URL` can't drop tables, truncate them or switch off the audit triggers.
//!
//! Grants are worked out from the schema every time, not kept per migration, so a new table gets
//! the same rules as the rest and `check` finds anything that differs.

use std::collections::BTreeSet;

use laravel::config::database::ConnectionConfig;
use laravel::db::sqlx::{AssertSqlSafe, Postgres};
use laravel::db::{Connection, DatabaseManager, Transaction};

use crate::config::database_roles::DatabaseRoles;

/// Tables the framework deletes rows from as part of its work: the queue, the cache and its
/// locks, sessions and feature flags.
const FRAMEWORK_DELETES: &[&str] = &[
    "cache",
    "cache_locks",
    "failed_jobs",
    "features",
    "job_batch_jobs",
    "job_batches",
    "jobs",
    "sessions",
];

/// The app's own tables it still hard-deletes from. Each comes off this list once it soft-deletes
/// instead (TODO.md, "Soft deletes only in the app's tables").
const TEMPORARY_DELETES: &[&str] = &[
    "document_workflow_fields",
    "document_workflow_levels",
    "document_workflow_participants",
    "dynamic_platform_configs",
    "dynamic_tenant_configs",
    "feature_changes",
    "folder_documents",
    "folder_shares",
    "folders",
    "group_members",
    "group_share_grants",
    "groups",
    "platform_config_rules",
    "platform_notification_settings",
    "recall_approval_members",
    "role_permissions",
    "roles",
    "telegram_accounts",
    "tenant_config_rules",
    "tenant_notification_settings",
    "tenant_permissions",
    "tenant_users",
    "tenants",
    "user_notification_settings",
    "user_permissions",
    "user_roles",
];

/// Only the owner reads or writes these.
const OWNER_ONLY: &[&str] = &["migrations"];

/// The trigger function `forbid_changes` puts on audit tables: the app may only add to them.
const AUDIT_TRIGGER_FUNCTION: &str = "forbid_audit_change";

const TABLE_PRIVILEGES: [&str; 7] = [
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "TRUNCATE",
    "REFERENCES",
    "TRIGGER",
];

/// Set on the app role, so one slow query or a transaction left open can't hold every request.
/// The owner role has none, so long migrations still finish.
const APP_SETTINGS: &[(&str, &str)] = &[
    ("statement_timeout", "30s"),
    ("lock_timeout", "10s"),
    ("idle_in_transaction_session_timeout", "60s"),
];

/// Above what the app, queue, scheduler and Reverb open together (10 each by default), with room
/// for commands.
const APP_CONNECTION_LIMIT: i32 = 60;

/// A role's login, read from a `postgres://` URL.
#[derive(Clone)]
pub struct Login {
    pub url: String,
    pub user: String,
    pub password: String,
    pub database: String,
}

impl Login {
    /// Reads the login in `url`, from the environment variable `variable`.
    pub fn parse(variable: &str, url: &str) -> laravel::Result<Self> {
        let invalid = |problem: &str| laravel::Error::msg(format!("{variable} {problem}."));
        let parsed = url::Url::parse(url).map_err(|_| invalid("isn't a URL"))?;
        if !matches!(parsed.scheme(), "postgres" | "postgresql") {
            return Err(invalid("must be a postgres:// URL"));
        }

        let decode = |part: &str| {
            percent_encoding::percent_decode_str(part)
                .decode_utf8()
                .map(|decoded| decoded.into_owned())
                .map_err(|_| invalid("has a name or password that isn't UTF-8"))
        };
        let user = decode(parsed.username())?;
        let password = decode(parsed.password().unwrap_or_default())?;
        let database = decode(parsed.path().trim_start_matches('/'))?;

        if !is_identifier(&user) || !is_identifier(&database) {
            return Err(invalid(
                "must name its user and database with lowercase letters, digits and underscores",
            ));
        }
        if password.is_empty() {
            return Err(invalid("needs a password"));
        }

        Ok(Self {
            url: url.to_owned(),
            user,
            password,
            database,
        })
    }

    /// The app role's login, from `DATABASE_URL`.
    pub fn app() -> laravel::Result<Self> {
        Self::from_config("DATABASE_URL", |roles| roles.app_url.clone())
    }

    /// The owner role's login, from `DATABASE_OWNER_URL`.
    pub fn owner() -> laravel::Result<Self> {
        Self::from_config("DATABASE_OWNER_URL", |roles| roles.owner_url.clone())
    }

    /// The superuser's login, from `DATABASE_SUPERUSER_URL`.
    pub fn superuser() -> laravel::Result<Self> {
        Self::from_config("DATABASE_SUPERUSER_URL", |roles| roles.superuser_url.clone())
    }

    fn from_config(variable: &str, url: impl Fn(&DatabaseRoles) -> Option<String>) -> laravel::Result<Self> {
        let url = url(laravel::config().section::<DatabaseRoles>())
            .filter(|url| !url.is_empty())
            .ok_or_else(|| laravel::Error::msg(format!("Set {variable}; see README \"Database roles\".")))?;

        Self::parse(variable, &url)
    }

    /// A connection as this role, closed when it's dropped.
    pub async fn connect(&self) -> laravel::Result<Connection<Postgres>> {
        laravel::resolve::<DatabaseManager>()
            .await?
            .connect(ConnectionConfig::new(self.url.clone()))?
            .typed::<Postgres>()
    }
}

/// Runs `work` with the owner role as the default connection, for development commands that
/// remove the rows they made, which the app role may not. Without `DATABASE_OWNER_URL` (tests, a
/// database without the roles) it runs on the default connection.
pub async fn as_owner<T>(work: impl Future<Output = laravel::Result<T>>) -> laravel::Result<T> {
    let Ok(owner) = Login::owner() else {
        return work.await;
    };
    laravel::resolve::<DatabaseManager>()
        .await?
        .add_connection(OWNER_CONNECTION, ConnectionConfig::new(owner.url));

    laravel::db::using_connection(OWNER_CONNECTION, work).await
}

const OWNER_CONNECTION: &str = "owner";

fn is_identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Makes `owner` the owner of the database, its `public` schema and everything in it, creating the
/// role if it's missing and setting its password. For a database made before the owner role
/// existed, or restored by the superuser. Run as the superuser.
pub async fn hand_to_owner(superuser: &Connection<Postgres>, owner: &Login) -> laravel::Result<()> {
    let is_superuser = superuser
        .query("SELECT rolsuper FROM pg_roles WHERE rolname = current_user")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    if !is_superuser {
        return Err(laravel::Error::msg(
            "DATABASE_SUPERUSER_URL must log in as a superuser.",
        ));
    }

    let password = quote_literal(superuser, &owner.password).await?;
    let role = &owner.user;
    superuser
        .transaction(async |tx| {
            let attributes = format!("LOGIN CREATEROLE PASSWORD {password}");
            if role_exists(tx, role).await? {
                run(tx, format!("ALTER ROLE {role} WITH {attributes}")).await?;
            } else {
                run(tx, format!("CREATE ROLE {role} WITH {attributes}")).await?;
            }
            run(tx, format!("ALTER DATABASE {} OWNER TO {role}", owner.database)).await?;
            run(tx, format!("ALTER SCHEMA public OWNER TO {role}")).await?;

            // Tables take their sequences with them; views and loose sequences go one by one.
            let objects = names(
                tx,
                "SELECT CASE c.relkind
                        WHEN 'v' THEN 'VIEW ' WHEN 'm' THEN 'MATERIALIZED VIEW ' WHEN 'S' THEN 'SEQUENCE '
                        ELSE 'TABLE ' END || quote_ident(c.relname)
                    FROM pg_class c
                    JOIN pg_namespace n ON n.oid = c.relnamespace
                    WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'm', 'S')
                    AND pg_get_userbyid(c.relowner) <> $1
                    AND NOT EXISTS (
                        SELECT 1 FROM pg_depend d
                        WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid AND d.deptype IN ('a', 'i')
                    )
                    UNION ALL
                    SELECT 'FUNCTION ' || p.oid::regprocedure::text
                    FROM pg_proc p
                    JOIN pg_namespace n ON n.oid = p.pronamespace
                    WHERE n.nspname = 'public' AND pg_get_userbyid(p.proowner) <> $1
                    UNION ALL
                    SELECT 'TYPE ' || quote_ident(t.typname)
                    FROM pg_type t
                    JOIN pg_namespace n ON n.oid = t.typnamespace
                    WHERE n.nspname = 'public' AND t.typtype IN ('e', 'd') AND pg_get_userbyid(t.typowner) <> $1",
                &[role],
            )
            .await?;
            for object in objects {
                run(tx, format!("ALTER {object} OWNER TO {role}")).await?;
            }

            Ok(())
        })
        .await
}

/// Creates the app role if it's missing, sets its password, limits and settings, and gives it
/// exactly the privileges below on every table, taking away any others. Run as the owner role.
pub async fn apply(owner: &Connection<Postgres>, app: &Login) -> laravel::Result<()> {
    let password = quote_literal(owner, &app.password).await?;
    let role = &app.user;

    owner
        .transaction(async |tx| {
            if role_exists(tx, role).await? {
                run(tx, format!("ALTER ROLE {role} WITH LOGIN PASSWORD {password}")).await?;
            } else {
                run(tx, format!("CREATE ROLE {role} WITH LOGIN PASSWORD {password}")).await?;
            }
            run(tx, format!("ALTER ROLE {role} CONNECTION LIMIT {APP_CONNECTION_LIMIT}")).await?;
            for (setting, value) in APP_SETTINGS {
                run(tx, format!("ALTER ROLE {role} SET {setting} = '{value}'")).await?;
            }

            run(tx, format!("GRANT CONNECT ON DATABASE {} TO {role}", app.database)).await?;
            run(tx, "REVOKE CREATE ON SCHEMA public FROM PUBLIC".to_owned()).await?;
            run(tx, format!("GRANT USAGE ON SCHEMA public TO {role}")).await?;

            let audit_tables = audit_tables(tx).await?;
            for table in tables(tx).await? {
                run(tx, format!("REVOKE ALL ON TABLE {table} FROM PUBLIC, {role}")).await?;
                let privileges = expected(&table, &audit_tables);
                if !privileges.is_empty() {
                    run(
                        tx,
                        format!("GRANT {} ON TABLE {table} TO {role}", privileges.join(", ")),
                    )
                    .await?;
                }
            }

            run(
                tx,
                format!("REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM PUBLIC, {role}"),
            )
            .await?;
            run(
                tx,
                format!("GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO {role}"),
            )
            .await?;

            // A baseline for tables made before the next run, such as by a plain `migrate`.
            run(
                tx,
                format!("ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE ON TABLES TO {role}"),
            )
            .await?;
            run(
                tx,
                format!("ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO {role}"),
            )
            .await?;

            Ok(())
        })
        .await
}

/// Everything about the app role and the schema that differs from what `apply` sets, one line
/// each. Empty when all is as it should be. Run as the owner role.
pub async fn check(owner: &Connection<Postgres>, app: &Login) -> laravel::Result<Vec<String>> {
    let role = app.user.as_str();
    let mut problems = Vec::new();

    let attributes = owner
        .query(
            "SELECT array_remove(ARRAY[
                    CASE WHEN rolsuper THEN 'SUPERUSER' END,
                    CASE WHEN rolcreaterole THEN 'CREATEROLE' END,
                    CASE WHEN rolcreatedb THEN 'CREATEDB' END,
                    CASE WHEN rolreplication THEN 'REPLICATION' END,
                    CASE WHEN rolbypassrls THEN 'BYPASSRLS' END,
                    CASE WHEN NOT rolcanlogin THEN 'NOLOGIN' END,
                    CASE WHEN rolconnlimit <> $2 THEN 'CONNECTION LIMIT ' || rolconnlimit END
                ], NULL)
            FROM pg_roles WHERE rolname = $1",
        )
        .bind(role)
        .bind(APP_CONNECTION_LIMIT)
        .scalar::<Vec<String>>()
        .await?;
    let Some(attributes) = attributes else {
        return Ok(vec![format!("The app role {role} doesn't exist.")]);
    };
    problems.extend(
        attributes
            .into_iter()
            .map(|attribute| format!("{role} has {attribute}.")),
    );

    let settings: BTreeSet<String> = owner
        .query(
            "SELECT coalesce(s.setconfig, '{}') FROM pg_roles r
            LEFT JOIN pg_db_role_setting s ON s.setrole = r.oid AND s.setdatabase = 0
            WHERE r.rolname = $1",
        )
        .bind(role)
        .scalar::<Vec<String>>()
        .await?
        .unwrap_or_default()
        .into_iter()
        .collect();
    for (setting, value) in APP_SETTINGS {
        if !settings.contains(&format!("{setting}={value}")) {
            problems.push(format!("{role} doesn't have {setting} = {value}."));
        }
    }

    let memberships = names_for(
        owner,
        "SELECT g.rolname FROM pg_auth_members m
            JOIN pg_roles g ON g.oid = m.roleid
            JOIN pg_roles r ON r.oid = m.member
            WHERE r.rolname = $1",
        &[role],
    )
    .await?;
    problems.extend(
        memberships
            .into_iter()
            .map(|group| format!("{role} is a member of {group}.")),
    );

    let owned = names_for(
        owner,
        "SELECT 'database ' || datname FROM pg_database WHERE pg_get_userbyid(datdba) = $1
            UNION ALL SELECT 'schema ' || nspname FROM pg_namespace WHERE pg_get_userbyid(nspowner) = $1
            UNION ALL SELECT 'relation ' || relname FROM pg_class WHERE pg_get_userbyid(relowner) = $1
            UNION ALL SELECT 'function ' || proname FROM pg_proc WHERE pg_get_userbyid(proowner) = $1",
        &[role],
    )
    .await?;
    problems.extend(owned.into_iter().map(|object| format!("{role} owns {object}.")));

    let not_owned = names_for(
        owner,
        "SELECT c.relname FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'm', 'S')
            AND c.relowner <> (SELECT oid FROM pg_roles WHERE rolname = current_user)",
        &[],
    )
    .await?;
    problems.extend(
        not_owned
            .into_iter()
            .map(|table| format!("{table} isn't owned by the owner role.")),
    );

    let schema = owner
        .query(
            "SELECT array_remove(ARRAY[
                CASE WHEN has_schema_privilege($1, 'public', 'CREATE') THEN 'CREATE on schema public' END,
                CASE WHEN NOT has_schema_privilege($1, 'public', 'USAGE') THEN 'no USAGE on schema public' END,
                CASE WHEN has_database_privilege($1, current_database(), 'CREATE') THEN 'CREATE on the database' END,
                CASE WHEN NOT has_database_privilege($1, current_database(), 'CONNECT') THEN 'no CONNECT on the database' END
            ], NULL)",
        )
        .bind(role)
        .scalar::<Vec<String>>()
        .await?
        .unwrap_or_default();
    problems.extend(schema.into_iter().map(|problem| format!("{role} has {problem}.")));

    let mut tx = owner.begin().await?;
    let audit_tables = audit_tables(&mut tx).await?;
    let tables = tables(&mut tx).await?;
    tx.rollback().await?;

    let granted: BTreeSet<String> = names_for(
        owner,
        "SELECT c.relname || ' ' || p.privilege
            FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            CROSS JOIN unnest(ARRAY['SELECT', 'INSERT', 'UPDATE', 'DELETE', 'TRUNCATE', 'REFERENCES', 'TRIGGER']) p(privilege)
            WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'm')
            AND has_table_privilege($1, c.oid, p.privilege)",
        &[role],
    )
    .await?
    .into_iter()
    .collect();
    for table in &tables {
        let wanted = expected(table, &audit_tables);
        for privilege in TABLE_PRIVILEGES {
            let has = granted.contains(&format!("{table} {privilege}"));
            match (has, wanted.contains(&privilege)) {
                (true, false) => problems.push(format!("{role} has {privilege} on {table}.")),
                (false, true) => problems.push(format!("{role} lacks {privilege} on {table}.")),
                _ => {}
            }
        }
    }

    let sequences = names_for(
        owner,
        "SELECT c.relname || CASE
                WHEN NOT has_sequence_privilege($1, c.oid, 'USAGE') THEN ': no USAGE'
                WHEN NOT has_sequence_privilege($1, c.oid, 'SELECT') THEN ': no SELECT'
                ELSE ': UPDATE' END
            FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public' AND c.relkind = 'S'
            AND (NOT has_sequence_privilege($1, c.oid, 'USAGE')
                OR NOT has_sequence_privilege($1, c.oid, 'SELECT')
                OR has_sequence_privilege($1, c.oid, 'UPDATE'))",
        &[role],
    )
    .await?;
    problems.extend(
        sequences
            .into_iter()
            .map(|sequence| format!("Sequence {sequence} for {role}.")),
    );

    Ok(problems)
}

/// What the app role may do on `table`.
fn expected(table: &str, audit_tables: &BTreeSet<String>) -> Vec<&'static str> {
    if OWNER_ONLY.contains(&table) {
        vec![]
    } else if audit_tables.contains(table) {
        vec!["SELECT", "INSERT"]
    } else if FRAMEWORK_DELETES.contains(&table) || TEMPORARY_DELETES.contains(&table) {
        vec!["SELECT", "INSERT", "UPDATE", "DELETE"]
    } else {
        vec!["SELECT", "INSERT", "UPDATE"]
    }
}

async fn tables(tx: &mut Transaction<'_, Postgres>) -> laravel::Result<Vec<String>> {
    names(
        tx,
        "SELECT c.relname FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p', 'v', 'm')",
        &[],
    )
    .await
}

async fn audit_tables(tx: &mut Transaction<'_, Postgres>) -> laravel::Result<BTreeSet<String>> {
    Ok(names(
        tx,
        "SELECT DISTINCT c.relname FROM pg_trigger t
            JOIN pg_class c ON c.oid = t.tgrelid
            JOIN pg_proc p ON p.oid = t.tgfoid
            WHERE p.proname = $1",
        &[AUDIT_TRIGGER_FUNCTION],
    )
    .await?
    .into_iter()
    .collect())
}

async fn role_exists(tx: &mut Transaction<'_, Postgres>, role: &str) -> laravel::Result<bool> {
    Ok(tx
        .query("SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1)")
        .bind(role)
        .scalar::<bool>()
        .await?
        .unwrap_or(false))
}

/// The text rows of `sql`, with `parameters` bound in order, inside a transaction.
async fn names(
    tx: &mut Transaction<'_, Postgres>,
    sql: &'static str,
    parameters: &[&str],
) -> laravel::Result<Vec<String>> {
    let mut query = tx.query(AssertSqlSafe(aggregated(sql)));
    for parameter in parameters {
        query = query.bind(parameter.to_string());
    }
    Ok(query.scalar::<Vec<String>>().await?.unwrap_or_default())
}

/// The text rows of `sql`, with `parameters` bound in order.
async fn names_for(
    connection: &Connection<Postgres>,
    sql: &'static str,
    parameters: &[&str],
) -> laravel::Result<Vec<String>> {
    let mut query = connection.query(AssertSqlSafe(aggregated(sql)));
    for parameter in parameters {
        query = query.bind(parameter.to_string());
    }
    Ok(query.scalar::<Vec<String>>().await?.unwrap_or_default())
}

/// `sql`'s rows of one text column as a single sorted array, so they come back as one value.
fn aggregated(sql: &str) -> String {
    format!("SELECT coalesce(array_agg(name ORDER BY name), '{{}}') FROM ({sql}) rows(name)")
}

/// `value` as an SQL string literal, quoted by the server: role passwords can't be bound.
async fn quote_literal(connection: &Connection<Postgres>, value: &str) -> laravel::Result<String> {
    connection
        .query("SELECT quote_literal($1)")
        .bind(value)
        .scalar::<String>()
        .await?
        .ok_or_else(|| laravel::Error::msg("quote_literal returned nothing"))
}

/// Runs a statement built from checked identifiers and server-quoted literals.
async fn run(tx: &mut Transaction<'_, Postgres>, statement: String) -> laravel::Result<()> {
    tx.query(AssertSqlSafe(statement)).statement().await?;
    Ok(())
}
