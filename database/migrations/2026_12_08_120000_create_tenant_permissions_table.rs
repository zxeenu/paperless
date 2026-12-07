use laravel::db::AnyTransaction;

/// The permissions a platform admin allows an organization. Roles and grants there can only use
/// these; removing one is a soft delete, so the history of what was allowed stays.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenant_permissions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("permission_id").references("permissions").restrict_on_delete();

            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.index(["tenant_id", "deleted_at"]);
        })
        .await
}
