use laravel::db::AnyTransaction;

/// The workflow types a plan includes, each with how many may be started per term. A type a
/// plan has no row for isn't available on it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plan_workflows", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("plan_id").references("plans").cascade_on_delete();
            // A `WorkflowType`, such as `electronic_signature`.
            table.string("workflow_type");
            // Empty means no limit.
            table.big_integer("max_per_term").nullable();
            table.timestamps();

            table.unique(["plan_id", "workflow_type"]);
        })
        .await
}
