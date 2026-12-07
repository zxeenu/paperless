use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("role_permissions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("role_id");
            table.foreign_uuid("permission_id").references("permissions").restrict_on_delete();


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

            table
                .foreign(["role_id", "tenant_id"])
                .references("roles", ["id", "tenant_id"])
                .restrict_on_delete();

            table.index(["role_id", "permission_id"]);
        })
        .await
}
