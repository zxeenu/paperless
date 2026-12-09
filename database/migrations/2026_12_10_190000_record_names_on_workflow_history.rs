use laravel::db::AnyTransaction;

/// Keeps who did what, as they were called then: names and emails can change later, and an
/// organization can be renamed, but a workflow's history and signed copies must not.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("document_workflow_audit_logs", |table| {
            table.string("actor_name").nullable();
            table.string("actor_email").nullable();
            table.string("impersonator_name").nullable();
            table.string("impersonator_email").nullable();
            table.string("tenant_name").nullable();
            table.string("tenant_domain").nullable();
        })
        .await?;
    tx.schema()
        .alter("document_workflow_participants", |table| {
            table.string("decided_name").nullable();
            table.string("decided_email").nullable();
        })
        .await?;

    // Entries from before this keep today's values: the best record there is of then.
    for sql in [
        "UPDATE document_workflow_audit_logs SET
            actor_name = (SELECT name FROM users WHERE users.id = document_workflow_audit_logs.user_id),
            actor_email = (SELECT email FROM users WHERE users.id = document_workflow_audit_logs.user_id),
            impersonator_name = (SELECT name FROM users WHERE users.id = document_workflow_audit_logs.impersonator_id),
            impersonator_email = (SELECT email FROM users WHERE users.id = document_workflow_audit_logs.impersonator_id),
            tenant_name = (SELECT name FROM tenants WHERE tenants.id = document_workflow_audit_logs.tenant_id),
            tenant_domain = (SELECT domain FROM tenants WHERE tenants.id = document_workflow_audit_logs.tenant_id)",
        "UPDATE document_workflow_participants SET
            decided_name = (SELECT name FROM users WHERE users.id = document_workflow_participants.user_id),
            decided_email = (SELECT email FROM users WHERE users.id = document_workflow_participants.user_id)
         WHERE decision_at IS NOT NULL",
    ] {
        tx.query(sql).statement().await?;
    }

    Ok(())
}
