use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_audit_logs", |table| {
            table.uuid("id").primary();

            table
                .foreign_uuid("document_workflow_id")
                .references("document_workflows")
                .restrict_on_delete();

            table.string("actor_type").default("user");

            table
                .foreign_uuid("user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.string("action");

            table.string("subject_type").nullable();
            table.uuid("subject_id").nullable();

            table.json("metadata").nullable();

            table.timestamp("created_at");

            table.index(["document_workflow_id", "created_at"]);
            table.index(["user_id", "created_at"]);
            table.index(["action"]);
            table.index(["subject_type", "subject_id"]);
        })
        .await
}
