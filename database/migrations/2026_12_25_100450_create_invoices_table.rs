use laravel::db::AnyTransaction;

/// What an organization owes for a month's requests approved to bill monthly, one invoice per
/// currency, with the tax as charged. Its lines are in `invoice_lines`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("invoices", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            // In sequence across the platform, such as `INV-2027-0001`.
            table.string("number").unique();
            // The span of time it bills for.
            table.timestamp("period_starts_at");
            table.timestamp("period_ends_at");
            table.string("currency").length(3);
            // In the currency's smallest unit.
            table.big_integer("subtotal_minor");
            // The tax charged, as it was: its name and rate, empty when there was none.
            table.string("tax_name").nullable();
            table.string("tax_rate").length(10).nullable();
            table.big_integer("tax_minor").default(0);
            table.big_integer("total_minor");
            table.timestamp("issued_at");
            table.timestamp("due_at");
            // `open`, `paid` or `void`.
            table.string("status");
            // Why it was voided, which the organization sees.
            table.text("reason").nullable();
            table.foreign_uuid("decided_by_user_id").nullable().references("users").null_on_delete();
            table.timestamp("decided_at").nullable();
            table.timestamps();

            table.index(["tenant_id", "issued_at"]);
            table.index(["status", "due_at"]);
        })
        .await
}
