use laravel::db::AnyTransaction;

/// Every try at making an approved workflow's signed copy, from the queue or someone's retry,
/// and how it went.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_signing_attempts", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_id");

            table.string("source");
            table.integer("attempt").default(1);
            table
                .foreign_uuid("requested_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.boolean("succeeded");
            table.text("error").nullable();
            table.boolean("will_retry").default(false);

            table.timestamps();

            table
                .foreign(["document_workflow_id", "tenant_id"])
                .references("document_workflows", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_signing_attempts_workflow_tenant_foreign");

            table.index(["document_workflow_id", "created_at"]);
        })
        .await
}
