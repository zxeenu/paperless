use laravel::db::AnyTransaction;

/// Organizations show their own logo, including on their login page. The image is a document
/// like any other file, so its storage key lives only in `documents`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("tenants", |table| {
            table.uuid("logo_document_id").nullable();

            // The logo must be one of the organization's own documents.
            table
                .foreign(["logo_document_id", "id"])
                .references("documents", ["id", "tenant_id"]);
        })
        .await
}
