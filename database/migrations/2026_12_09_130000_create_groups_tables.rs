use laravel::db::AnyTransaction;

/// Named sets of an organization's members, such as HR, that things can be shared with.
/// `group_share_grants` lists who may share with each group. Deleted groups are kept, with their
/// members and grants, but grant nothing.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("groups", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");

            table.string("name");
            table.string("description").nullable();

            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            // Lets members, grants and shares reference (id, tenant_id), so they can't cross tenants.
            table.unique(["id", "tenant_id"]);

            table.index(["tenant_id", "deleted_at"]);
        })
        .await?;

    for name in ["group_members", "group_share_grants"] {
        tx.schema()
            .create(name, |table| {
                table.uuid("id").primary();
                table.foreign_uuid("tenant_id").references("tenants");
                table.uuid("group_id");
                table.foreign_uuid("user_id").references("users").restrict_on_delete();

                table.timestamps();

                table
                    .foreign(["group_id", "tenant_id"])
                    .references("groups", ["id", "tenant_id"])
                    .restrict_on_delete();

                table.unique(["group_id", "user_id"]);
                table.index(["tenant_id", "user_id"]);
            })
            .await?;
    }

    Ok(())
}
