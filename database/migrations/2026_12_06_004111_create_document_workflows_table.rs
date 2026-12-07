use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflows", |table| {
            table.uuid("id").primary();

            table.uuid("original_document_id");
            table.string("original_document_sha256").nullable();

            table.uuid("signed_document_id").nullable();
            table.string("signed_document_sha256").nullable();

            table
                .foreign_uuid("created_by_user_id")
                .references("users")
                .restrict_on_delete();

            table.foreign_uuid("tenant_id").references("tenants");

            table.string("name");
            table.string("type");
            table.string("status").default("draft");

            table.small_integer("max_level");
            table.small_integer("current_level").nullable();

            table.string("previous_workflow_status").nullable();
            table.small_integer("previous_current_level").nullable();

            table.string("recall_policy").default("owner");

            table.timestamp("recalled_at").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("completed_at").nullable();

            table.timestamp("deactivated_at").nullable();
            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("recalled_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table
                .foreign_uuid("deactivated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table
                .foreign(["original_document_id", "tenant_id"])
                .references("documents", ["id", "tenant_id"]);
            table
                .foreign(["signed_document_id", "tenant_id"])
                .references("documents", ["id", "tenant_id"]);

            table.unique("signed_document_id");
            table.unique(["id", "tenant_id"]);

            table.index(["original_document_id", "status"]);
            table.index(["created_by_user_id", "status"]);
            table.index(["tenant_id", "status"]);
        })
        .await
}
