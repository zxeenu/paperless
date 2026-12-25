use laravel::db::{AnyTransaction, Driver};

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

            // The malware scan of the stored file: `pending` until clamd answers, then `clean`,
            // `infected` or `failed`; `not_scanned` for files the app made, and for uploads where no
            // scanner is configured (development only). `scan_result` names what was found, or why
            // the scan failed.
            table.string("scan_status").default("not_scanned");
            table.string("scan_result").nullable();
            table.timestamp("scanned_at").nullable();
            // An infected file is moved under `quarantine/` rather than deleted, so it can be
            // looked at; a scheduled job deletes it after the retention period.
            table.timestamp("quarantined_at").nullable();
            table.timestamp("quarantine_deleted_at").nullable();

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
            table.index(["scan_status"]);
            table.index(["quarantined_at"]);
        })
        .await?;

    // For a plan's live storage total (`billing::usage::storage_bytes`): PostgreSQL can answer
    // the sum from the index alone.
    let storage_index = match tx.driver() {
        Driver::Postgres => "CREATE INDEX documents_tenant_size ON documents (tenant_id) INCLUDE (size_bytes)",
        _ => "CREATE INDEX documents_tenant_size ON documents (tenant_id, size_bytes)",
    };
    tx.query(storage_index).statement().await?;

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
