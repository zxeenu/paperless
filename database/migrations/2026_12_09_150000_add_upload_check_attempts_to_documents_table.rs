use laravel::db::AnyTransaction;

/// Counts the checks that found a stalled upload's file missing from storage, so the upload can
/// be given up on after a few.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("documents", |table| {
            table.integer("upload_check_attempts").default(0);
        })
        .await
}
