use laravel::db::{AnyTransaction, col};

use crate::models::require_version_increments;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflows", |table| {
            table.uuid("id").primary();
            // Workflows are edited and decided on concurrently, so writes compare-and-swap on it.
            table.big_integer("version").default(1);

            table.uuid("original_document_id");
            table.string("original_document_sha256").nullable();

            table.uuid("signed_document_id").nullable();
            table.string("signed_document_sha256").nullable();

            table
                .foreign_uuid("created_by_user_id")
                .references("users")
                .restrict_on_delete();

            table.foreign_uuid("tenant_id").references("tenants");

            table.string("name");
            table.string("type");
            table.string("status").default("draft");

            table.small_integer("max_level");
            table.small_integer("current_level").nullable();

            table.string("previous_workflow_status").nullable();
            table.small_integer("previous_current_level").nullable();

            table.string("recall_policy").default("owner");

            // The organization's audit-trail languages when the workflow was created, by code:
            // the checks and the signed copy read these, so changing the setting later doesn't
            // reach a workflow already under way.
            table.json("audit_trail_languages").default(r#"["en"]"#);

            table.timestamp("recalled_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.text("cancellation_reason").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("completed_at").nullable();

            table.timestamp("deactivated_at").nullable();
            table.timestamp("deleted_at").nullable();

            table
                .foreign_uuid("recalled_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table
                .foreign_uuid("cancelled_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table
                .foreign_uuid("deactivated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table
                .foreign(["original_document_id", "tenant_id"])
                .references("documents", ["id", "tenant_id"]);
            table
                .foreign(["signed_document_id", "tenant_id"])
                .references("documents", ["id", "tenant_id"]);

            table.unique("signed_document_id");
            table.unique(["id", "tenant_id"]);

            table.index(["original_document_id", "status"]);
            table.index(["created_by_user_id", "status"]);
            table.index(["tenant_id", "status"]);
            // Checking a PDF looks it up by its hash: any signed copy, or an organization's originals.
            table.index("signed_document_sha256");
            table.index(["tenant_id", "original_document_sha256"]);

            table.check("document_workflows_max_level_check", col("max_level").gt(0));
            table.check(
                "document_workflows_current_level_check",
                col("current_level").is_null() | col("current_level").between(1, col("max_level")),
            );
            table.check(
                "document_workflows_previous_current_level_check",
                col("previous_current_level").is_null() | col("previous_current_level").between(1, col("max_level")),
            );
        })
        .await?;

    // The app checks before writing, but only the database can make a duplicate impossible: a
    // document has at most one workflow that is ongoing or approved. Discarded drafts don't
    // count. A partial index, so PostgreSQL (the app) and SQLite (the tests) only.
    tx.query(
        "CREATE UNIQUE INDEX document_workflows_one_ongoing_per_document
        ON document_workflows (original_document_id)
        WHERE deleted_at IS NULL AND status IN ('draft', 'pending', 'recall_pending', 'approved')",
    )
    .statement()
    .await?;

    require_version_increments(tx, "document_workflows").await
}
