use laravel::db::{AnyTransaction, col};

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
            table.unique(["id", "tenant_id"]);

            // Positions and sizes are fractions of the page; whether a box fits on the page is
            // checked by the app, which allows for rounding at the edge.
            table.check("document_workflow_fields_page_check", col("page").gt(0));
            for column in ["x", "y", "width", "height"] {
                table.check(
                    format!("document_workflow_fields_{column}_check"),
                    col(column).between(0, 1),
                );
            }
        })
        .await
}
