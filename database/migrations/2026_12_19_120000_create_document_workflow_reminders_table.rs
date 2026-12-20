use laravel::db::AnyTransaction;

/// Reminders to signatories who haven't decided, due half-way through their level's SLA. Sent by
/// `SendSignatureReminders`, or cancelled once they're no longer needed.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_workflow_reminders", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants");
            table.uuid("document_workflow_id");
            table.uuid("document_workflow_participant_id");

            table.timestamp("due_at");
            // When the level's SLA runs out for this signatory.
            table.timestamp("deadline_at");
            table.timestamp("sent_at").nullable();
            table.timestamp("cancelled_at").nullable();
            // When the workflow's history recorded the deadline passing, so it's recorded once.
            table.timestamp("deadline_passed_at").nullable();

            table.timestamps();

            table
                .foreign(["document_workflow_id", "tenant_id"])
                .references("document_workflows", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_reminders_workflow_tenant_foreign");
            table
                .foreign(["document_workflow_participant_id", "tenant_id"])
                .references("document_workflow_participants", ["id", "tenant_id"])
                .cascade_on_delete()
                .name("document_workflow_reminders_participant_tenant_foreign");

            table.index(["due_at"]);
            table.index(["deadline_at"]);
            table.index(["document_workflow_id"]);
            table.index(["document_workflow_participant_id"]);
        })
        .await
}
