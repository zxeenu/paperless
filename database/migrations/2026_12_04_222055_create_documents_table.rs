use laravel::db::AnyTransaction;

use crate::models::require_version_increments;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("documents", |table| {
            table.uuid("id").primary();
            table.big_integer("version").default(1);

            // Saved signatures are stored as documents too, so lists need to tell them apart.
            table.string("kind").default("document");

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
            // Checks that found a stalled upload's file missing from storage, so the upload can
            // be given up on after a few.
            table.integer("upload_check_attempts").default(0);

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
            table.index(["tenant_id", "kind"]);
        })
        .await?;

    require_version_increments(tx, "documents").await?;

    // Organizations show their own logo, including on their login page. The image is a document
    // like any other file, so its storage key lives only in `documents`; it's added here because
    // `tenants` is created before `documents`.
    tx.schema()
        .alter("tenants", |table| {
            table.uuid("logo_document_id").nullable();

            // The logo must be one of the organization's own documents.
            table
                .foreign(["logo_document_id", "id"])
                .references("documents", ["id", "tenant_id"]);
        })
        .await
}
