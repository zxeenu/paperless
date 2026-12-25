use laravel::db::AnyTransaction;

/// The organizations a private plan is offered to. Platform admins choose them; a plan that
/// isn't private is offered to every organization and has no rows here.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plan_tenants", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("plan_id").references("plans").cascade_on_delete();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            table.timestamps();

            table.unique(["plan_id", "tenant_id"]);
            table.index("tenant_id");
        })
        .await
}
