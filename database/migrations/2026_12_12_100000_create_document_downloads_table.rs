use laravel::db::AnyTransaction;

use crate::models::forbid_changes;

/// Every time someone opened or downloaded a document or a signed copy, append-only: who (and who
/// was impersonating them), from where, and when.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_downloads", |table| {
            table.uuid("id").primary();
            // No foreign keys: an audit entry keeps the ids and names as they were, and deleting
            // an organization, a person or a document never changes it (see `forbid_changes`).

            table.uuid("tenant_id");
            // The file that went out: the original, or a signed copy.
            table.uuid("document_id");
            // The original the file belongs to, so its log also lists its signed copies.
            table.uuid("original_document_id");
            // For a signed copy, its workflow.
            table.uuid("document_workflow_id").nullable();

            table.uuid("user_id").nullable();
            table.uuid("impersonator_id").nullable();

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
        .await?;

    forbid_changes(tx, "document_downloads").await
}
