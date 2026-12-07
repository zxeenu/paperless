use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_recalls", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_id");

            table
                .foreign_uuid("requested_by_user_id")
                .references("users")
                .restrict_on_delete();

            table.text("reason").nullable();

            table.string("status").default("pending");

            table
                .foreign_uuid("reviewed_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamp("reviewed_at").nullable();
            table.text("review_comment").nullable();

            table.timestamp("completed_at").nullable();

            table.timestamps();

            table
                .foreign(["document_workflow_id", "tenant_id"])
                .references("document_workflows", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_recalls_workflow_tenant_foreign");

            table.index(["document_workflow_id", "status"]);
            table.index(["requested_by_user_id", "status"]);
            table.index(["reviewed_by_user_id"]);
        })
        .await
}
