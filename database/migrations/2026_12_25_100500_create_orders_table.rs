use laravel::db::AnyTransaction;

/// What organizations ask for: a plan (new, upgrade, downgrade) or packs of extra workflows, and
/// what a platform admin decided. Only `billing::fulfil` turns one into a change of plan.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            // `plan` or `top_up`.
            table.string("kind");
            // `requested`, `awaiting_payment`, `active_unpaid`, `paid`, `waived`, `declined` or
            // `cancelled`.
            table.string("status");
            // The plan asked for, on a plan order.
            table.foreign_uuid("plan_id").nullable().references("plans").restrict_on_delete();
            // `new_term`, `upgrade` or `downgrade`, worked out when it was asked for.
            table.string("plan_change").nullable();
            // The term it was priced against, then the one it changed.
            table
                .foreign_uuid("subscription_id")
                .nullable()
                .references("subscriptions")
                .null_on_delete();
            // In the currency's smallest unit: as worked out, and as the reviewer set it.
            table.big_integer("amount_minor");
            table.big_integer("adjusted_amount_minor").nullable();
            table.string("currency").length(3);
            // The tax on a request paid for directly, as charged; billed monthly, the invoice
            // carries it instead.
            table.string("tax_name").nullable();
            table.string("tax_rate").length(10).nullable();
            table.big_integer("tax_minor").default(0);
            // The invoice that bills it, when it's billed monthly.
            table.foreign_uuid("invoice_id").nullable().references("invoices").restrict_on_delete();
            // From whoever asked, and the reviewer's reason.
            table.text("note").nullable();
            table.text("reason").nullable();
            table.foreign_uuid("requested_by_user_id").nullable().references("users").null_on_delete();
            table.foreign_uuid("decided_by_user_id").nullable().references("users").null_on_delete();
            table.timestamp("decided_at").nullable();
            table.timestamps();

            table.index(["tenant_id", "status"]);
            table.index(["status", "created_at"]);
            table.index(["invoice_id"]);
        })
        .await
}
