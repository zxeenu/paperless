use laravel::db::AnyTransaction;

/// Every time someone opened or downloaded a document or a signed copy, append-only: who (and who
/// was impersonating them), from where, and when.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_downloads", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            // The file that went out: the original, or a signed copy.
            table.foreign_uuid("document_id").references("documents").cascade_on_delete();
            // The original the file belongs to, so its log also lists its signed copies.
            table
                .foreign_uuid("original_document_id")
                .references("documents")
                .cascade_on_delete();
            // For a signed copy, its workflow.
            table
                .foreign_uuid("document_workflow_id")
                .nullable()
                .references("document_workflows")
                .null_on_delete();

            table
                .foreign_uuid("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table
                .foreign_uuid("impersonator_id")
                .nullable()
                .references("users")
                .null_on_delete();

            // As they were called then, since names and emails change.
            table.string("user_name").nullable();
            table.string("user_email").nullable();
            table.string("impersonator_name").nullable();
            table.string("filename");

            // `opened` in the browser, or `downloaded` to save.
            table.string("action");
            table.string("ip_address").nullable();
            table.text("user_agent").nullable();

            table.timestamp("created_at");

            table.index(["original_document_id", "created_at"]);
            table.index(["tenant_id", "created_at"]);
        })
        .await
}
