use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_levels", |table| {
            table.uuid("id").primary();

            table
                .foreign_uuid("document_workflow_id")
                .references("document_workflows")
                .cascade_on_delete();

            table.small_integer("level");
            table.string("name").nullable();
            table.string("status").default("pending");

            table.timestamp("activated_at").nullable();
            table.timestamp("completed_at").nullable();

            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.index(["document_workflow_id", "level"]);
            table.index(["document_workflow_id", "status"]);
        })
        .await
}
