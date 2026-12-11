use laravel::db::AnyTransaction;

/// What a signatory filled a box with when they approved, such as the text they typed. The box
/// itself (`document_workflow_fields`) stays as it was placed.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_field_values", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_field_id").unique();

            table.text("value");

            table.timestamps();

            // Kept with the decision it belongs to: a box with a value can't be deleted.
            table
                .foreign(["document_workflow_field_id", "tenant_id"])
                .references("document_workflow_fields", ["id", "tenant_id"])
                .restrict_on_delete()
                .name("document_workflow_field_values_field_tenant_foreign");
        })
        .await
}
