use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_participants", |table| {
            table.uuid("id").primary();

            table
                .foreign_uuid("document_workflow_level_id")
                .references("document_workflow_levels")
                .cascade_on_delete();

            table.foreign_uuid("user_id").references("users").restrict_on_delete();

            table
                .foreign_uuid("user_signature_document_id")
                .nullable()
                .references("user_signature_documents")
                .restrict_on_delete();

            table.string("user_signature_sha256").nullable();

            table.string("status").default("pending");

            table.timestamp("decision_at").nullable();
            table.text("rejection_reason").nullable();

            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.index(["document_workflow_level_id", "status"]);
            table.index(["user_id", "status"]);
        })
        .await
}
