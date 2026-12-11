use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.string("email").unique();
            table.string("role").default("customer");
            // An IANA timezone they chose to read times in; the organization's when unset.
            table.string("timezone").nullable();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.remember_token();

            // Two-factor sign-in: the authenticator secret (encrypted), set before it's
            // confirmed; when it was confirmed with a first code; hashes of the unused
            // recovery codes (encrypted); and the last time step accepted, so no code works twice.
            table.text("two_factor_secret").nullable();
            table.timestamp("two_factor_confirmed_at").nullable();
            table.text("two_factor_recovery_codes").nullable();
            table.big_integer("two_factor_last_step").nullable();

            // Platform admins disable sign-in for a user without deleting them.
            table.timestamp("disabled_at").nullable();
            table
                .foreign_uuid("disabled_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.uuid("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await
}
