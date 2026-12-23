use laravel::db::AnyTransaction;

/// Each time someone was removed from an organization, so its admins can see former members and
/// let them back in. Kept apart from `tenant_users`, so membership checks never see removed people.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenant_user_removals", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            table.foreign_uuid("user_id").references("users").cascade_on_delete();

            // Their `tenant_users.role`, given back if they're reactivated.
            table.string("role").default("customer");
            table.timestamp("removed_at");
            table
                .foreign_uuid("removed_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.timestamp("reactivated_at").nullable();
            table
                .foreign_uuid("reactivated_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.timestamps();

            table.index(["tenant_id", "user_id"]);
        })
        .await
}
