use laravel::db::AnyTransaction;

/// The Telegram account each person connected for notifications: the username they gave, and,
/// once they pressed Start on the bot, the ids to reach them, confirmed with a code sent there.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("telegram_accounts", |table| {
            table.uuid("id").primary();

            table
                .foreign_uuid("user_id")
                .references("users")
                .cascade_on_delete();
            // Lowercase, without the @.
            table.string("username");
            // In the bot link, so the Start can be matched to this connection.
            table.string("start_token").unique();
            table.big_integer("telegram_user_id").nullable();
            table.big_integer("chat_id").nullable();
            table.string("code_hash").nullable();
            table.timestamp("code_expires_at").nullable();
            table.integer("attempts").default(0);
            table.timestamp("verified_at").nullable();

            table.timestamps();

            table.unique(["user_id"]);
        })
        .await
}
