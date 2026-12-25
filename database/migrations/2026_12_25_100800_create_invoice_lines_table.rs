use laravel::db::AnyTransaction;

/// Each request an invoice bills for, as it was then.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("invoice_lines", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("invoice_id").references("invoices").cascade_on_delete();
            table.foreign_uuid("order_id").references("orders").restrict_on_delete();
            table.string("description");
            // In the invoice's currency's smallest unit, before tax.
            table.big_integer("amount_minor");
            table.timestamps();

            table.index(["invoice_id"]);
        })
        .await
}
