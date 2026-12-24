//! What `app_user`, the database user the app runs as, may do with each table. Only PostgreSQL
//! has database users; `db:grants` sets these after every migration and checks them.

use laravel::db::{self, AnyTransaction, sqlx::AssertSqlSafe};

pub const APP_USER: &str = "app_user";

/// Tables that only grow: the app adds entries and reads them, but can't change or remove one, so
/// the history can't be quietly edited. They have no foreign keys, keeping ids and names as they
/// were, so deleting an organization or a person never has to change them.
pub const AUDIT_TABLES: [&str; 6] = [
    "document_workflow_audit_logs",
    "user_logs",
    "impersonation_logs",
    "document_downloads",
    "folder_logs",
    "legal_acceptances",
];

/// Every table privilege PostgreSQL has, so a check also catches one granted by mistake.
const PRIVILEGES: [&str; 7] = [
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "TRUNCATE",
    "REFERENCES",
    "TRIGGER",
];

/// What `app_user` should have on `table`: rows only, never `TRUNCATE`, and less on audit tables
/// and the migrations table. Reading every table is what lets backups, which run as `app_user`,
/// dump it.
pub fn intended(table: &str) -> &'static [&'static str] {
    if AUDIT_TABLES.contains(&table) {
        &["SELECT", "INSERT"]
    } else if table == "migrations" {
        &["SELECT"]
    } else {
        &["SELECT", "INSERT", "UPDATE", "DELETE"]
    }
}

/// A table where `app_user`'s privileges aren't what's intended.
#[derive(Debug, PartialEq, Eq)]
pub struct Difference {
    pub table: String,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
}

/// Gives `app_user` what's intended on every table and sequence, then checks it. Run as the
/// tables' owner, `migration_user`: on a table it doesn't own the grants change nothing, and that
/// table comes back as a difference.
pub async fn apply() -> laravel::Result<Vec<Difference>> {
    ensure_app_user_exists().await?;
    let tables = tables().await?;

    db::transaction(async |tx: &mut AnyTransaction<'_>| {
        for (table, quoted) in &tables {
            run(tx, format!("REVOKE ALL ON TABLE {quoted} FROM {APP_USER}")).await?;
            run(
                tx,
                format!("GRANT {} ON TABLE {quoted} TO {APP_USER}", intended(table).join(", ")),
            )
            .await?;
        }
        run(
            tx,
            format!("GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO {APP_USER}"),
        )
        .await
    })
    .await?;

    differences().await
}

/// Tables where `app_user`'s privileges differ from [`intended`].
pub async fn differences() -> laravel::Result<Vec<Difference>> {
    let privileges = PRIVILEGES.map(|privilege| format!("('{privilege}')")).join(", ");
    let rows = db::default_connection()?
        .query(AssertSqlSafe(format!(
            "SELECT c.relname AS name, p.privilege, has_table_privilege('{APP_USER}', c.oid, p.privilege) AS granted
            FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            CROSS JOIN (VALUES {privileges}) AS p(privilege)
            WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p')
            ORDER BY c.relname, p.privilege"
        )))
        .select()
        .await?;

    let mut differences: Vec<Difference> = Vec::new();
    for row in rows {
        let table: String = row.try_get("name")?;
        let privilege: String = row.try_get("privilege")?;
        let granted: bool = row.try_get("granted")?;
        let wanted = intended(&table).contains(&privilege.as_str());
        if granted == wanted {
            continue;
        }

        if differences.last().is_none_or(|difference| difference.table != table) {
            differences.push(Difference {
                table: table.clone(),
                missing: Vec::new(),
                extra: Vec::new(),
            });
        }
        let difference = differences.last_mut().expect("just pushed");
        if wanted {
            difference.missing.push(privilege);
        } else {
            difference.extra.push(privilege);
        }
    }

    Ok(differences)
}

async fn ensure_app_user_exists() -> laravel::Result<()> {
    let app_user = APP_USER;
    let exists = db::query!("SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = {app_user})")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    if exists {
        return Ok(());
    }

    Err(laravel::Error::msg(format!(
        "There's no {APP_USER} database user: create it with infra/postgres/create-users.sh."
    )))
}

/// Every table in the public schema, with its name quoted for SQL.
async fn tables() -> laravel::Result<Vec<(String, String)>> {
    db::query!(
        "SELECT c.relname AS name, quote_ident(c.relname) AS quoted
        FROM pg_class c
        JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p')"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| Ok((row.try_get("name")?, row.try_get("quoted")?)))
    .collect()
}

async fn run(tx: &mut AnyTransaction<'_>, statement: String) -> laravel::Result<()> {
    tx.query(AssertSqlSafe(statement)).statement().await?;
    Ok(())
}
