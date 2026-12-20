use laravel::db::AnyTransaction;

/// Invitations to join an organization, whether or not the email address has an
/// account. Nothing is written to `users` or `tenant_users` until the person accepts.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_creation_requests", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            table.string("email");
            table
                .foreign_uuid("invited_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            // What accepting gives them: `member`, `admin` or `former`.
            table.string("access").default("member");

            // SHA-256 of the emailed token; the token itself is never stored.
            table.string("token_hash").unique();
            table.timestamp("expires_at");
            // `pending`, `accepted` or `revoked`; a pending one past `expires_at` has expired.
            table.string("status").default("pending");

            table.timestamp("accepted_at").nullable();
            table
                .foreign_uuid("accepted_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("revoked_at").nullable();
            table
                .foreign_uuid("revoked_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.timestamps();

            table.index(["tenant_id", "email", "status"]);
        })
        .await
}
