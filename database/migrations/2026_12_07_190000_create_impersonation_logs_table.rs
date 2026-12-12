use laravel::db::AnyTransaction;

use crate::models::forbid_changes;

/// Every request made while someone impersonates another user, so their actions can be traced
/// back to the real person.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("impersonation_logs", |table| {
            table.uuid("id").primary();
            // No foreign keys: an audit entry keeps the ids and names as they were, and deleting
            // an organization, a person or a document never changes it (see `forbid_changes`).

            table.uuid("tenant_id").nullable();
            table.uuid("impersonator_id");
            table.uuid("user_id");

            // As they were called then, since names and emails change.
            table.string("impersonator_name");
            table.string("impersonator_email");
            table.string("user_name");
            table.string("user_email");

            table.string("method");
            table.string("path");
            table.text("query").nullable();
            table.string("route").nullable();
            table.integer("status");

            table.string("ip_address").nullable();
            table.text("user_agent").nullable();

            table.timestamp("created_at");

            table.index(["impersonator_id", "created_at"]);
            table.index(["user_id", "created_at"]);
            table.index(["tenant_id", "created_at"]);
        })
        .await?;

    forbid_changes(tx, "impersonation_logs").await
}
