use laravel::db::AnyTransaction;

/// The real user behind an action taken while impersonating; `user_id` stays the one acted as.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("document_workflow_audit_logs", |table| {
            table
                .foreign_uuid("impersonator_id")
                .nullable()
                .references("users")
                .restrict_on_delete();
            table.index(["impersonator_id", "created_at"]);
        })
        .await
}
