use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_fields", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_participant_id");

            table.string("type");

            table.integer("page");

            table.decimal("x", 8, 7);
            table.decimal("y", 8, 7);
            table.decimal("width", 8, 7);
            table.decimal("height", 8, 7);

            table.small_integer("rotation").default(0);
            table.decimal("scale", 5, 2).default(1.0);
            table.boolean("required").default(true);

            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table
                .foreign(["document_workflow_participant_id", "tenant_id"])
                .references("document_workflow_participants", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_fields_participant_tenant_foreign");

            table.index(["document_workflow_participant_id"]);
        })
        .await
}
