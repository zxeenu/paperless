use laravel::config::Section;

/// The bot Paperless talks through. Without a token nothing is sent; each kind of message also has
/// its own feature flag (`ops_telegram`, an organization's `telegram_notifications`).
#[derive(Clone, Section)]
pub struct Telegram {
    #[env("TELEGRAM_BOT_TOKEN")]
    pub bot_token: Option<String>,

    /// The bot's username, such as `paperless_doc_bot`, for links that open a chat with it.
    #[env("TELEGRAM_BOT_USERNAME")]
    pub bot_username: Option<String>,

    /// The ops group (a supergroup with topics) that hears how the platform is doing.
    #[env("TELEGRAM_OPS_CHAT_ID")]
    pub ops_chat_id: Option<String>,

    /// The topic for the daily heartbeat; without one, it goes to the group's general topic.
    #[env("TELEGRAM_HEARTBEAT_TOPIC_ID")]
    pub heartbeat_topic_id: Option<i64>,

    /// The topic for alerts as problems happen.
    #[env("TELEGRAM_ALERTS_TOPIC_ID")]
    pub alerts_topic_id: Option<i64>,

    /// The topic for billing: new requests and transfer slips to review.
    #[env("TELEGRAM_BILLING_TOPIC_ID")]
    pub billing_topic_id: Option<i64>,
}

/// When ops messages go out. Kept apart from the app, whose clock stays in UTC.
#[derive(Clone, Section)]
pub struct Ops {
    /// An IANA timezone such as `Indian/Maldives`.
    #[env("OPS_TIMEZONE", default = "UTC")]
    pub timezone: String,

    /// The local hour (0–23) the daily heartbeat is sent.
    #[env("OPS_HEARTBEAT_HOUR", default = 9)]
    pub heartbeat_hour: i8,

    /// The deployed build, such as `deploy-2026-12-09`, for the heartbeat.
    #[env("APP_VERSION")]
    pub version: Option<String>,

    /// Set by CI runners such as GitHub Actions, so their messages say they came from one. Empty
    /// counts as unset, so tests can pin it off on a runner.
    #[env("CI")]
    pub ci: Option<String>,
}
