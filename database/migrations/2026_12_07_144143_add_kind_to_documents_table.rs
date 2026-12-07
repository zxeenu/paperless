use laravel::db::AnyTransaction;

/// Saved signatures are stored as documents too, so the documents list needs to tell them apart.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("documents", |table| {
            table.string("kind").default("document");
            table.index(["tenant_id", "kind"]);
        })
        .await
}
