use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_permissions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("user_id").references("users").restrict_on_delete();
            table.foreign_uuid("permission_id").references("permissions").restrict_on_delete();

            table.timestamp("expires_at").nullable();

            table.timestamp("deactivated_at").nullable();
            table
                .foreign_uuid("deactivated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.index(["tenant_id", "user_id", "permission_id"]);
        })
        .await
}
