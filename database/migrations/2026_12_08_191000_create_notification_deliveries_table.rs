use laravel::db::AnyTransaction;

/// Every notification meant for someone, on each channel: the outbox for email and Telegram
/// (`pending` until sent, retried, `failed` once retries run out), sent, or skipped because a
/// setting turned it off. Sent in-app rows are the person's inbox.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notification_deliveries", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("user_id").references("users");
            table.string("type");
            table.string("channel");
            table.string("status");
            table.string("skipped_by").nullable();
            // Why it wasn't sent: a setting (`skipped_by` says whose), or the channel can't reach them.
            table.string("skip_reason").nullable();

            table.string("title");
            table.text("body");
            table.string("path").nullable();
            // What the title and body are written in, so an email's or Telegram message's own words
            // match them even if the organization's language changes before it's sent.
            table.string("language");

            table.timestamp("read_at").nullable();

            // The outbox: each attempt to send, the last error, and when to try next.
            table.integer("attempts").default(0);
            table.text("last_error").nullable();
            table.timestamp("next_attempt_at").nullable();
            // Which queued job may send it, and until when; past that, the relay queues it again.
            table.uuid("claim_id").nullable();
            table.timestamp("claimed_until").nullable();
            table.timestamp("sent_at").nullable();

            table.timestamps();

            table.index(["tenant_id", "user_id", "channel", "status", "read_at"]);
            table.index(["tenant_id", "created_at"]);
            table.index(["status", "next_attempt_at"]);
        })
        .await
}
