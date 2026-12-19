use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_levels", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_id");

            table.small_integer("level");
            table.string("name").nullable();
            table.string("status").default("pending");
            // Days its signatories have to decide once it's active; none when left empty.
            table.small_integer("sla_days").nullable();

            table.timestamp("activated_at").nullable();
            table.timestamp("completed_at").nullable();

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
                .cascade_on_delete();

            table.unique(["id", "tenant_id"]);

            table.index(["document_workflow_id", "level"]);
            table.index(["document_workflow_id", "status"]);

            table.check("document_workflow_levels_level_check", col("level").gt(0));
            table.check(
                "document_workflow_levels_sla_days_check",
                col("sla_days").is_null() | col("sla_days").gt(0),
            );
        })
        .await?;

    // A workflow's levels have distinct numbers, and at most one is active at a time; removed
    // levels don't count. Partial indexes, so PostgreSQL (the app) and SQLite (the tests) only.
    for sql in [
        "CREATE UNIQUE INDEX document_workflow_levels_unique_level
        ON document_workflow_levels (document_workflow_id, level)
        WHERE deleted_at IS NULL",
        "CREATE UNIQUE INDEX document_workflow_levels_one_active
        ON document_workflow_levels (document_workflow_id)
        WHERE status = 'active' AND deleted_at IS NULL",
    ] {
        tx.query(sql).statement().await?;
    }

    Ok(())
}
