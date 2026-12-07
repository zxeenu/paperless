use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_audit_logs", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_id");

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

            table
                .foreign(["document_workflow_id", "tenant_id"])
                .references("document_workflows", ["id", "tenant_id"])
                .restrict_on_delete()
                .name("document_workflow_audit_logs_workflow_tenant_foreign");

            table.index(["document_workflow_id", "created_at"]);
            table.index(["user_id", "created_at"]);
            table.index(["action"]);
            table.index(["subject_type", "subject_id"]);
        })
        .await
}
