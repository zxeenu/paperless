use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("documents", |table| {
            table.uuid("id").primary();
            table.big_integer("version").default(1);

            table.string("storage_key").unique();
            table.string("original_filename");
            table.string("content_type");

            table.big_integer("size_bytes").nullable();
            table.string("sha256").nullable();

            table.foreign_uuid("tenant_id").references("tenants");

            table
                .foreign_uuid("created_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamp("upload_started").use_current();
            table.timestamp("upload_ended").nullable();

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

            // Lets tenant-owned children reference (id, tenant_id), so their tenant must match.
            table.unique(["id", "tenant_id"]);

            table.index(["created_by_user_id"]);
            table.index(["deactivated_at"]);
            table.index(["deleted_at"]);
            table.index(["tenant_id", "deactivated_at", "deleted_at"]);
        })
        .await
}
