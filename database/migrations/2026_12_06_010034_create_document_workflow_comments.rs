use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_comments", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_id");

            table.foreign_uuid("user_id").references("users").restrict_on_delete();

            table.text("body");

            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table
                .foreign(["document_workflow_id", "tenant_id"])
                .references("document_workflows", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_comments_workflow_tenant_foreign");

            table.index(["document_workflow_id", "created_at"]);
            table.index(["user_id"]);
        })
        .await
}
