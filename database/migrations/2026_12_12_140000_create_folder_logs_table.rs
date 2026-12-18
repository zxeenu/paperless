use laravel::db::AnyTransaction;

/// Every change to a folder, append-only: who made it (and who was impersonating them), what
/// changed, and when.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("folder_logs", |table| {
            table.uuid("id").primary();
            // No foreign keys: an audit entry keeps the ids and names as they were, and deleting
            // an organization, a person or a folder never changes it (app_user may only add to it: `db:grants`).

            table.uuid("tenant_id");
            table.uuid("folder_id");

            table.uuid("actor_id").nullable();
            table.uuid("impersonator_id").nullable();

            // As they were called then, since names and emails change.
            table.string("actor_name").nullable();
            table.string("actor_email").nullable();
            table.string("impersonator_name").nullable();
            table.string("impersonator_email").nullable();
            table.string("folder_name");

            // Such as `folder.renamed` or `document.added`.
            table.string("action");
            table.json("metadata").nullable();

            table.timestamp("created_at");

            table.index(["tenant_id", "folder_id", "created_at"]);
        })
        .await
}
