use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_participants", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_level_id");

            table.foreign_uuid("user_id").references("users").restrict_on_delete();

            table.uuid("user_signature_document_id").nullable();

            table.string("user_signature_sha256").nullable();

            table.string("status").default("pending");

            table.timestamp("decision_at").nullable();
            table.text("rejection_reason").nullable();

            // Who decided, as they were called then: names and emails can change later.
            table.string("decided_name").nullable();
            table.string("decided_email").nullable();
            // Their name in the organization's other languages then, by language code.
            table.json("decided_aliases").nullable();
            // How they proved it was them when deciding: `two_factor`, `password`, or empty for
            // not at all.
            table.string("identity_confirmed_with").nullable();

            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table
                .foreign(["document_workflow_level_id", "tenant_id"])
                .references("document_workflow_levels", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_participants_level_tenant_foreign");
            table
                .foreign(["user_signature_document_id", "tenant_id"])
                .references("user_signature_documents", ["id", "tenant_id"])
                .restrict_on_delete()
                .name("document_workflow_participants_signature_tenant_foreign");

            table.unique(["id", "tenant_id"]);

            table.index(["document_workflow_level_id", "status"]);
            table.index(["user_id", "status"]);
        })
        .await?;

    // Someone signs once in a level. A removed participation doesn't count, so they can be added
    // again with a fresh one. Partial, so PostgreSQL (the app) and SQLite (the tests) only.
    tx.query(
        "CREATE UNIQUE INDEX document_workflow_participants_once_per_level
        ON document_workflow_participants (document_workflow_level_id, user_id)
        WHERE deleted_at IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
