use laravel::db::AnyTransaction;

/// Workflows are edited and decided on concurrently, so writes compare-and-swap on a version.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("document_workflows", |table| {
            table.big_integer("version").default(1);
        })
        .await
}
