use laravel::db::AnyTransaction;

use crate::models::forbid_changes;

/// Every change to a person's account, append-only: who changed it (and who was impersonating
/// them), in which organization, what changed, and when.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_logs", |table| {
            table.uuid("id").primary();
            // No foreign keys: an audit entry keeps the ids and names as they were, and deleting
            // an organization, a person or a document never changes it (see `forbid_changes`).

            // The account it's about.
            table.uuid("user_id");
            // The organization it happened in; `None` for the account itself (name, password,
            // sign-in, two-factor), which every organization they belong to sees.
            table.uuid("tenant_id").nullable();

            table.uuid("actor_id").nullable();
            table.uuid("impersonator_id").nullable();

            // As they were called then, since names and emails change.
            table.string("actor_name").nullable();
            table.string("actor_email").nullable();
            table.string("impersonator_name").nullable();
            table.string("impersonator_email").nullable();
            table.string("tenant_name").nullable();

            table.string("action");
            table.json("metadata").nullable();

            table.timestamp("created_at");

            table.index(["user_id", "created_at"]);
            table.index(["tenant_id", "user_id", "created_at"]);
        })
        .await?;

    forbid_changes(tx, "user_logs").await
}
