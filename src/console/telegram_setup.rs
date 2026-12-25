use std::collections::BTreeMap;

use laravel::console::{Console, command};
use laravel::feature;
use serde_json::Value;

use crate::config::telegram::Telegram;
use crate::features;
use crate::telegram::bot_get;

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

    let me = bot_get(token, "getMe").await?;
    let Some(bot) = me["result"]["username"].as_str().map(str::to_string) else {
        missing(console, "Bot");
        let reason = me["description"].as_str().unwrap_or("no reason given");
        console.line(format!(
            "  Telegram refused the token: {reason}. Check TELEGRAM_BOT_TOKEN."
        ));
        return Ok(1);
    };
    done(console, &format!("The token belongs to @{bot}"));

    let reply = bot_get(token, "getUpdates").await?;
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
        console.line("  2. In its settings, switch on Topics, and add the topics Heartbeat, Alerts and Billing.");
        console.line(format!("  3. Add @{bot} to the group as a member."));
        console.line(format!(
            "  4. Send /start@{bot} inside each of the Heartbeat, Alerts and Billing topics, then run this again."
        ));
        console.line(format!(
            "  Bots in groups only see commands addressed to them, so a plain mention of @{bot} won't show up."
        ));
        return Ok(0);
    };
    done(console, &format!("@{bot} is in {} ({id})", group.title));

    let topics: Vec<(&str, Option<i64>, Option<i64>)> = [
        ("Heartbeat", "heartbeat", telegram.heartbeat_topic_id),
        ("Alerts", "alert", telegram.alerts_topic_id),
        ("Billing", "billing", telegram.billing_topic_id),
    ]
    .into_iter()
    .map(|(name, word, configured)| (name, topic_named(group, word, configured), configured))
    .collect();
    let wanted: Vec<&str> = topics
        .iter()
        .filter(|(_, topic, _)| topic.is_none())
        .map(|(name, _, _)| *name)
        .collect();
    if !group.has_topics {
        missing(console, "Topics");
        console.line(format!(
            "  Switch on Topics in {}'s settings, add Heartbeat, Alerts and Billing, then send /start@{bot} inside each and run this again.",
            group.title
        ));
    } else if !wanted.is_empty() {
        let noun = if wanted.len() > 1 { "topics" } else { "topic" };
        let wanted = match wanted.split_last() {
            Some((last, [])) => last.to_string(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        };
        missing(console, &format!("{wanted} {noun}"));
        console.line(format!(
            "  Send /start@{bot} inside the {wanted} {noun} (not General), then run this again. Left empty, messages go to General."
        ));
    } else {
        let found: Vec<String> = topics
            .iter()
            .map(|(name, topic, _)| format!("{name} is {}", optional(*topic)))
            .collect();
        done(console, &format!("Topics: {}", found.join(", ")));
    }

    let configured_username = telegram
        .bot_username
        .as_deref()
        .map(|name| name.trim().trim_start_matches('@').to_lowercase());
    let matches = configured_username.as_deref() == Some(bot.to_lowercase().as_str())
        && configured_chat == Some(id.to_string().as_str())
        && topics.iter().all(|(_, topic, configured)| topic == configured);
    if matches {
        done(console, ".env has the bot and these ids");
    } else {
        missing(console, ".env");
        console.line("  Paste these into .env, replacing any old ones:");
        console.line("");
        console.line(format!("TELEGRAM_BOT_USERNAME={bot}"));
        console.line(format!("TELEGRAM_OPS_CHAT_ID={id}"));
        for (name, topic, _) in &topics {
            console.line(format!(
                "TELEGRAM_{}_TOPIC_ID={}",
                name.to_uppercase(),
                optional(*topic)
            ));
        }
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

    if matches && switched_on && topics.iter().all(|(_, topic, _)| topic.is_some()) {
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
    if laravel::config().app.env.is_production() {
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
