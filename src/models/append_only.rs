//! Audit tables that can only grow.

use laravel::db::{AnyTransaction, Driver};

/// Refuses every `UPDATE` and `DELETE` on `table`, and on PostgreSQL `TRUNCATE` too, whoever runs
/// them, so the history can't be quietly edited. Called by the migrations that create audit
/// tables. They have no foreign keys, keeping ids and names as they were, so deleting an
/// organization or a person never has to change them.
pub async fn forbid_changes(tx: &mut AnyTransaction<'_>, table: &str) -> laravel::Result<()> {
    if !table.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
        return Err(laravel::Error::msg(format!("not a table name: {table}")));
    }

    let statements = match tx.driver() {
        Driver::Postgres => vec![
            "CREATE OR REPLACE FUNCTION forbid_audit_change() RETURNS trigger AS $$
            BEGIN
                RAISE EXCEPTION '% is an audit table: its entries can''t be changed or removed', TG_TABLE_NAME
                    USING ERRCODE = 'insufficient_privilege';
            END
            $$ LANGUAGE plpgsql"
                .to_string(),
            format!(
                "CREATE TRIGGER {table}_forbid_changes
                BEFORE UPDATE OR DELETE ON {table}
                FOR EACH ROW EXECUTE FUNCTION forbid_audit_change()"
            ),
            format!(
                "CREATE TRIGGER {table}_forbid_truncate
                BEFORE TRUNCATE ON {table}
                FOR EACH STATEMENT EXECUTE FUNCTION forbid_audit_change()"
            ),
        ],
        // Tests run on SQLite.
        Driver::Sqlite => ["UPDATE", "DELETE"]
            .iter()
            .map(|operation| {
                format!(
                    "CREATE TRIGGER {table}_forbid_{lower}
                    BEFORE {operation} ON {table}
                    BEGIN
                        SELECT RAISE(ABORT, '{table} is an audit table: its entries can''t be changed or removed');
                    END",
                    lower = operation.to_lowercase()
                )
            })
            .collect(),
        driver => {
            return Err(laravel::Error::msg(format!(
                "no audit trigger is written for {driver:?}"
            )));
        }
    };

    for statement in statements {
        tx.query(laravel::db::sqlx::AssertSqlSafe(statement))
            .statement()
            .await?;
    }

    Ok(())
}
