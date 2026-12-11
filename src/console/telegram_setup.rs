use std::collections::BTreeMap;

use laravel::console::{Console, command};
use laravel::feature;
use laravel::http::client;
use serde_json::Value;

use crate::config::telegram::Telegram;
use crate::features;
use crate::telegram::without_token;

/// A chat the bot has seen a message in, with the topics those messages were posted in.
struct SeenChat {
    title: String,
    kind: String,
    has_topics: bool,
    topics: BTreeMap<i64, Option<String>>,
}

/// Walks through setting up the Telegram ops group: checks each step, says what to do for what's
/// missing, and prints the `.env` lines to paste. Reads only, so it's safe to run any time;
/// Telegram keeps what the bot has seen for 24 hours.
#[command("telegram:setup")]
async fn telegram_setup(console: &mut Console) -> laravel::Result<u8> {
    let telegram = laravel::config().section::<Telegram>().clone();

    let Some(token) = telegram.bot_token.as_deref() else {
        missing(console, "Bot token");
        console.line("  1. In Telegram, message @BotFather and send /newbot. Choose a name and a username.");
        console.line("  2. Put the token it gives you in .env as TELEGRAM_BOT_TOKEN=..., then run this again.");
        return Ok(1);
    };
    done(console, "Bot token is set");

    let me: Value = client::get(format!("https://api.telegram.org/bot{token}/getMe"))
        .await
        .map_err(without_token(token))?
        .json()
        .map_err(without_token(token))?;
    let Some(bot) = me["result"]["username"].as_str().map(str::to_string) else {
        missing(console, "Bot");
        let reason = me["description"].as_str().unwrap_or("no reason given");
        console.line(format!(
            "  Telegram refused the token: {reason}. Check TELEGRAM_BOT_TOKEN."
        ));
        return Ok(1);
    };
    done(console, &format!("The token belongs to @{bot}"));

    let reply: Value = client::get(format!("https://api.telegram.org/bot{token}/getUpdates"))
        .await
        .map_err(without_token(token))?
        .json()
        .map_err(without_token(token))?;
    if reply["ok"] != Value::Bool(true) {
        missing(console, "Messages the bot has seen");
        let reason = reply["description"].as_str().unwrap_or("no reason given");
        console.line(format!("  Telegram refused: {reason}."));
        return Ok(1);
    }

    let chats = seen_chats(&reply["result"]);
    let configured_chat = telegram.ops_chat_id.as_deref().map(str::trim);
    let groups: Vec<(&i64, &SeenChat)> = chats.iter().filter(|(_, chat)| chat.kind != "private").collect();
    let Some((id, group)) = groups
        .iter()
        .find(|(id, _)| configured_chat == Some(id.to_string().as_str()))
        .or_else(|| groups.first())
    else {
        missing(console, "Ops group");
        console.line("  1. Create a group in Telegram, for example \"Paperless ops\".");
        console.line("  2. In its settings, switch on Topics, and add the topics Heartbeat and Alerts.");
        console.line(format!("  3. Add @{bot} to the group as a member."));
        console.line(format!(
            "  4. Send /start@{bot} inside the Heartbeat topic and inside the Alerts topic, then run this again."
        ));
        console.line(format!(
            "  Bots in groups only see commands addressed to them, so a plain mention of @{bot} won't show up."
        ));
        return Ok(0);
    };
    done(console, &format!("@{bot} is in {} ({id})", group.title));

    let heartbeat = topic_named(group, "heartbeat", telegram.heartbeat_topic_id);
    let alerts = topic_named(group, "alert", telegram.alerts_topic_id);
    if !group.has_topics {
        missing(console, "Topics");
        console.line(format!(
            "  Switch on Topics in {}'s settings, add Heartbeat and Alerts, then send /start@{bot} inside each and run this again.",
            group.title
        ));
    } else if heartbeat.is_none() || alerts.is_none() {
        let wanted: Vec<&str> = [("Heartbeat", heartbeat), ("Alerts", alerts)]
            .into_iter()
            .filter(|(_, topic)| topic.is_none())
            .map(|(name, _)| name)
            .collect();
        let topics = if wanted.len() > 1 { "topics" } else { "topic" };
        let wanted = wanted.join(" and ");
        missing(console, &format!("{wanted} {topics}"));
        console.line(format!(
            "  Send /start@{bot} inside the {wanted} {topics} (not General), then run this again. Left empty, messages go to General."
        ));
    } else {
        done(
            console,
            &format!(
                "Topics: Heartbeat is {}, Alerts is {}",
                optional(heartbeat),
                optional(alerts)
            ),
        );
    }

    let configured_username = telegram
        .bot_username
        .as_deref()
        .map(|name| name.trim().trim_start_matches('@').to_lowercase());
    let matches = configured_username.as_deref() == Some(bot.to_lowercase().as_str())
        && configured_chat == Some(id.to_string().as_str())
        && telegram.heartbeat_topic_id == heartbeat
        && telegram.alerts_topic_id == alerts;
    if matches {
        done(console, ".env has the bot and these ids");
    } else {
        missing(console, ".env");
        console.line("  Paste these into .env, replacing any old ones:");
        console.line("");
        console.line(format!("TELEGRAM_BOT_USERNAME={bot}"));
        console.line(format!("TELEGRAM_OPS_CHAT_ID={id}"));
        console.line(format!("TELEGRAM_HEARTBEAT_TOPIC_ID={}", optional(heartbeat)));
        console.line(format!("TELEGRAM_ALERTS_TOPIC_ID={}", optional(alerts)));
        console.line("");
        console.line("  On the server, apply them with `docker compose up -d`.");
    }

    let mut switched_on = true;
    for (name, active) in [
        ("telegram", feature::active(features::telegram).await?),
        ("ops_telegram", feature::active(features::ops_telegram).await?),
    ] {
        if active {
            done(console, &format!("The `{name}` feature is on"));
        } else {
            switched_on = false;
            missing(console, &format!("The `{name}` feature"));
            console.line(format!(
                "  Run `{}`, or switch it on under Platform → Features.",
                app_command(&format!("feature:enable {name}"))
            ));
        }
    }

    if matches && switched_on && heartbeat.is_some() && alerts.is_some() {
        console.success(format!(
            "All set. Run `{}` to send the heartbeat and a test alert.",
            app_command("ops:test")
        ));
    }

    Ok(0)
}

fn done(console: &mut Console, step: &str) {
    console.line(format!("✓ {step}"));
}

fn missing(console: &mut Console, step: &str) {
    console.line(format!("✗ {step}"));
}

/// How to run an app command here: through Compose on a server, `laravel` elsewhere.
fn app_command(command: &str) -> String {
    if laravel::config().app.env.to_string() == "production" {
        format!("docker compose run --rm app {command}")
    } else {
        format!("laravel {command}")
    }
}

/// The group's topic whose name contains `word`, or the one `.env` already names if the bot has
/// seen it.
fn topic_named(group: &SeenChat, word: &str, configured: Option<i64>) -> Option<i64> {
    group
        .topics
        .iter()
        .find(|(_, name)| name.as_deref().is_some_and(|name| name.to_lowercase().contains(word)))
        .map(|(topic, _)| *topic)
        .or_else(|| configured.filter(|topic| group.topics.contains_key(topic)))
}

fn optional(topic: Option<i64>) -> String {
    topic.map(|topic| topic.to_string()).unwrap_or_default()
}

/// Every chat in the updates, by id. A topic's name shows on its creation message, which messages
/// in the topic reply to.
fn seen_chats(updates: &Value) -> BTreeMap<i64, SeenChat> {
    let mut chats: BTreeMap<i64, SeenChat> = BTreeMap::new();

    for update in updates.as_array().into_iter().flatten() {
        let Some(message) = ["message", "edited_message", "my_chat_member", "channel_post"]
            .iter()
            .find_map(|kind| update.get(*kind))
        else {
            continue;
        };
        let chat = &message["chat"];
        let Some(id) = chat["id"].as_i64() else {
            continue;
        };
        let title = chat["title"]
            .as_str()
            .or_else(|| chat["first_name"].as_str())
            .unwrap_or("untitled");
        let entry = chats.entry(id).or_insert_with(|| SeenChat {
            title: title.to_string(),
            kind: chat["type"].as_str().unwrap_or("unknown").to_string(),
            has_topics: false,
            topics: BTreeMap::new(),
        });
        entry.has_topics |= chat["is_forum"].as_bool().unwrap_or(false);

        if let Some(topic) = message["message_thread_id"].as_i64() {
            let name = message["forum_topic_created"]["name"]
                .as_str()
                .or_else(|| message["reply_to_message"]["forum_topic_created"]["name"].as_str())
                .map(str::to_string);
            let known = entry.topics.entry(topic).or_default();
            if known.is_none() {
                *known = name;
            }
        }
    }

    chats
}
