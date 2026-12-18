use laravel::db::{AnyTransaction, col};

/// Folders people make to share documents. A document can be in many folders; a folder is seen by
/// its owner, by everyone in the organization when its visibility is `organization`, and by the
/// people and groups in `folder_shares`, some of whom may add documents to it. Folders, and
/// documents taken out of them, are soft-deleted.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("folders", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table
                .foreign_uuid("owner_user_id")
                .references("users")
                .restrict_on_delete();

            table.string("name");
            table.string("visibility").default("private");
            // Whether everyone who can see the folder may also see the approvals of workflows on
            // its documents.
            table.boolean("show_workflows").default(false);

            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.unique(["id", "tenant_id"]);

            table.index(["tenant_id", "owner_user_id"]);
            table.index(["tenant_id", "visibility"]);
            table.index(["tenant_id", "deleted_at"]);
        })
        .await?;

    tx.schema()
        .create("folder_documents", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("folder_id");
            table.uuid("document_id");
            table
                .foreign_uuid("added_by_user_id")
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
                .foreign(["folder_id", "tenant_id"])
                .references("folders", ["id", "tenant_id"])
                .restrict_on_delete();
            table
                .foreign(["document_id", "tenant_id"])
                .references("documents", ["id", "tenant_id"])
                .restrict_on_delete();

            // Not unique: a document taken out and filed again gets a new row, keeping the old one.
            table.index(["folder_id", "document_id", "deleted_at"]);
            table.index(["document_id", "deleted_at"]);
        })
        .await?;

    tx.schema()
        .create("folder_shares", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("folder_id");
            table
                .foreign_uuid("user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();
            table.uuid("group_id").nullable();
            table
                .foreign_uuid("shared_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();
            // Whether they may add their own documents to it too.
            table.boolean("can_add_documents").default(false);

            table.timestamps();

            table
                .foreign(["folder_id", "tenant_id"])
                .references("folders", ["id", "tenant_id"])
                .restrict_on_delete();
            table
                .foreign(["group_id", "tenant_id"])
                .references("groups", ["id", "tenant_id"])
                .restrict_on_delete();

            table.check(
                "folder_shares_one_target_check",
                (col("user_id").is_not_null() & col("group_id").is_null())
                    | (col("user_id").is_null() & col("group_id").is_not_null()),
            );

            table.unique(["folder_id", "user_id"]);
            table.unique(["folder_id", "group_id"]);
            table.index(["tenant_id", "user_id"]);
            table.index(["group_id"]);
        })
        .await
}
