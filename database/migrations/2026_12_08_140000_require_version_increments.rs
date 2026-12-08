use laravel::db::{AnyTransaction, Driver};

/// Hooks can stop `update!` on a versioned model, but bulk updates and raw SQL skip them. This
/// rejects any update to a versioned table that doesn't move `version` forward by exactly one,
/// which is what `versioned_update()` does.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let statements: &[&str] = match tx.driver() {
        Driver::Postgres => &[
            "CREATE FUNCTION require_version_increment() RETURNS trigger AS $$
            BEGIN
                IF NEW.version IS DISTINCT FROM OLD.version + 1 THEN
                    RAISE EXCEPTION '% is versioned: update it with versioned_update()', TG_TABLE_NAME
                        USING ERRCODE = 'check_violation';
                END IF;

                RETURN NEW;
            END
            $$ LANGUAGE plpgsql",
            "CREATE TRIGGER documents_require_version_increment
            BEFORE UPDATE ON documents
            FOR EACH ROW EXECUTE FUNCTION require_version_increment()",
            "CREATE TRIGGER document_workflows_require_version_increment
            BEFORE UPDATE ON document_workflows
            FOR EACH ROW EXECUTE FUNCTION require_version_increment()",
        ],
        // Tests run on SQLite.
        Driver::Sqlite => &[
            "CREATE TRIGGER documents_require_version_increment
            BEFORE UPDATE ON documents
            FOR EACH ROW WHEN NEW.version IS NOT OLD.version + 1
            BEGIN
                SELECT RAISE(ABORT, 'documents is versioned: update it with versioned_update()');
            END",
            "CREATE TRIGGER document_workflows_require_version_increment
            BEFORE UPDATE ON document_workflows
            FOR EACH ROW WHEN NEW.version IS NOT OLD.version + 1
            BEGIN
                SELECT RAISE(ABORT, 'document_workflows is versioned: update it with versioned_update()');
            END",
        ],
        Driver::MySql | Driver::MariaDb => {
            return Err(laravel::Error::msg("version triggers are only written for PostgreSQL and SQLite"));
        }
    };

    for statement in statements {
        tx.query(*statement).statement().await?;
    }

    Ok(())
}
