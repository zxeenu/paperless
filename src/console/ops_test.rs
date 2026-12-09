use laravel::console::{Console, command};
use laravel::feature;

use crate::config::telegram::Telegram;
use crate::features;
use crate::ops;
use crate::telegram::{self, OpsTopic};

/// Send the heartbeat and a test alert to the Telegram ops group now, to check its settings.
#[command("ops:test")]
async fn ops_test(console: &mut Console) -> laravel::Result<u8> {
    let telegram = laravel::config().section::<Telegram>().clone();
    if telegram.bot_token.is_none() || telegram.ops_chat_id.is_none() {
        console.error("Set TELEGRAM_BOT_TOKEN and TELEGRAM_OPS_CHAT_ID first.");
        return Ok(1);
    }
    if !feature::active(features::telegram).await? {
        console.error("Telegram is switched off for the whole platform; turn it on with `feature:enable telegram`.");
        return Ok(1);
    }
    if !feature::active(features::ops_telegram).await? {
        console.error("The `ops_telegram` feature is off; turn it on with `feature:enable ops_telegram`.");
        return Ok(1);
    }

    telegram::post_to_ops(OpsTopic::Heartbeat, &ops::heartbeat().await?).await?;
    telegram::post_to_ops(
        OpsTopic::Alerts,
        "🧪 A test alert. Real ones look like this, and arrive here as problems happen.",
    )
    .await?;

    console.success("Sent the heartbeat and a test alert; check both topics.");

    Ok(0)
}
