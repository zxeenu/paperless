# Shared by backup, restore and schedule. Sourced, not run.

# The database and the bucket are staged here, then backed up together as one snapshot.
STAGING=/staging

# rclone reaches RustFS inside the network, without going through Traefik.
# No config file: the remote is defined by the variables below.
export RCLONE_CONFIG=/dev/null
export RCLONE_CONFIG_RUSTFS_TYPE=s3
export RCLONE_CONFIG_RUSTFS_PROVIDER=Other
export RCLONE_CONFIG_RUSTFS_ENDPOINT=http://rustfs:9000
export RCLONE_CONFIG_RUSTFS_ACCESS_KEY_ID="$RUSTFS_ACCESS_KEY"
export RCLONE_CONFIG_RUSTFS_SECRET_ACCESS_KEY="$RUSTFS_SECRET_KEY"
export RCLONE_CONFIG_RUSTFS_FORCE_PATH_STYLE=true

log() {
    echo "$(date '+%Y-%m-%d %H:%M:%S %Z') $*"
}

# Posts to the ops group's Alerts topic, if Telegram is configured; otherwise only logs.
alert() {
    log "ALERT: $1"
    [ -n "${TELEGRAM_BOT_TOKEN:-}" ] && [ -n "${TELEGRAM_OPS_CHAT_ID:-}" ] || return 0
    curl -fsS --max-time 20 "https://api.telegram.org/bot$TELEGRAM_BOT_TOKEN/sendMessage" \
        --data-urlencode "chat_id=$TELEGRAM_OPS_CHAT_ID" \
        ${TELEGRAM_ALERTS_TOPIC_ID:+--data-urlencode "message_thread_id=$TELEGRAM_ALERTS_TOPIC_ID"} \
        --data-urlencode "parse_mode=HTML" \
        --data-urlencode "text=🟢 <b>${APP_NAME:-Paperless}</b> · ${DOMAIN:-server}
$1" >/dev/null || log "Couldn't post the alert to Telegram."
}

require_repository() {
    if [ -z "${RESTIC_REPOSITORY:-}" ] || [ -z "${RESTIC_PASSWORD:-}" ]; then
        echo "BACKUP_REPOSITORY and BACKUP_PASSWORD must be set in .env." >&2
        return 1
    fi
}
