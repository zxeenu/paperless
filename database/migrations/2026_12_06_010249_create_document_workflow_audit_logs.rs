use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_audit_logs", |table| {
            table.uuid("id").primary();
            // No foreign keys: an audit entry keeps the ids and names as they were, and deleting
            // an organization, a person or a document never changes it (app_user may only add to it: `db:grants`).

            table.uuid("tenant_id");
            table.uuid("document_workflow_id");

            table.string("actor_type").default("user");

            table.uuid("user_id").nullable();
            // The real user behind an action taken while impersonating; `user_id` stays the one
            // acted as.
            table.uuid("impersonator_id").nullable();

            // Who did it and for which organization, as they were called then: names, emails and
            // organizations can be renamed later, but a workflow's history and signed copies must
            // not change.
            table.string("actor_name").nullable();
            table.string("actor_email").nullable();
            table.string("impersonator_name").nullable();
            table.string("impersonator_email").nullable();
            table.string("tenant_name").nullable();
            table.string("tenant_domain").nullable();
            // The same names in the other languages the organization used then, by language code,
            // such as `{"dv": "…"}`; empty when there were none.
            table.json("actor_aliases").nullable();
            table.json("impersonator_aliases").nullable();
            table.json("tenant_aliases").nullable();

            // Where a person's action came from: the IP address and browser of their request.
            // Empty for Paperless's own entries.
            table.string("ip_address").nullable();
            table.text("user_agent").nullable();

            table.string("action");

            table.string("subject_type").nullable();
            table.uuid("subject_id").nullable();

            table.json("metadata").nullable();

            table.timestamp("created_at");

            table.index(["document_workflow_id", "created_at"]);
            table.index(["user_id", "created_at"]);
            table.index(["impersonator_id", "created_at"]);
            table.index(["action"]);
            table.index(["subject_type", "subject_id"]);
        })
        .await
}
