use laravel::db::AnyTransaction;

/// The app checks both rules before writing, but only the database can make a duplicate
/// impossible: a document has at most one workflow that is ongoing or approved, and a
/// workflow's levels have distinct numbers. Discarded drafts and removed levels don't count.
///
/// Partial indexes, so PostgreSQL (the app) and SQLite (the tests) only.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE UNIQUE INDEX document_workflows_one_ongoing_per_document
        ON document_workflows (original_document_id)
        WHERE deleted_at IS NULL AND status IN ('draft', 'pending', 'recall_pending', 'approved')",
        "CREATE UNIQUE INDEX document_workflow_levels_unique_level
        ON document_workflow_levels (document_workflow_id, level)
        WHERE deleted_at IS NULL",
    ] {
        tx.query(sql).statement().await?;
    }

    Ok(())
}
