use laravel::db::AnyTransaction;

/// Each try at paying for an order or an invoice: a transfer slip an organization uploaded for review, or a
/// payment a platform admin recorded. Reviews are kept, never overwritten.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payments", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            // What it pays: an order, or an invoice.
            table.foreign_uuid("order_id").nullable().references("orders").cascade_on_delete();
            table.foreign_uuid("invoice_id").nullable().references("invoices").cascade_on_delete();
            // `bank_slip` or `manual`.
            table.string("provider");
            // `uploading`, `in_review`, `approved` or `rejected`.
            table.string("status");
            // In the currency's smallest unit: what was due, tax included, when it was sent.
            table.big_integer("amount_minor");
            table.string("currency").length(3);
            // The slip, on a bank slip.
            table.foreign_uuid("document_id").nullable().references("documents").null_on_delete();
            // The transfer's reference, as the organization gave it.
            table.string("reference").nullable();
            table.foreign_uuid("submitted_by_user_id").nullable().references("users").null_on_delete();
            table.foreign_uuid("reviewed_by_user_id").nullable().references("users").null_on_delete();
            table.timestamp("reviewed_at").nullable();
            // Why it was rejected, which the organization sees.
            table.text("reason").nullable();
            table.timestamps();

            table.index(["order_id"]);
            table.index(["invoice_id"]);
            table.index(["status", "created_at"]);
            table.index(["document_id"]);
        })
        .await
}
