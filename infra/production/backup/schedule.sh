#!/bin/sh
# Runs the backup once a day at BACKUP_HOUR in TZ, alerting the ops group when it fails or when
# no repository is configured.
set -u
. /usr/local/lib/backup-lib.sh

hour=$(printf '%02d' "${BACKUP_HOUR:-2}")
log "Backing up daily at $hour:00 ($TZ)."

# As PID 1 the shell ignores SIGTERM unless trapped, and docker compose stop would wait.
trap 'exit 0' TERM INT

last=""
while true; do
    today=$(date +%F)
    if [ "$(date +%H)" = "$hour" ] && [ "$last" != "$today" ]; then
        last=$today
        if ! require_repository 2>/dev/null; then
            alert "⚠️ <b>Backups aren't configured</b>
Set BACKUP_REPOSITORY and BACKUP_PASSWORD in <code>infra/production/.env</code>, then <code>docker compose up -d backup</code>."
        elif ! output=$(backup 2>&1); then
            echo "$output"
            alert "🚨 <b>The nightly backup failed</b>
<pre>$(echo "$output" | tail -n 8 | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g')</pre>
See <code>docker compose logs backup</code> on the server."
        else
            echo "$output"
        fi
    fi
    sleep 60 &
    wait $!
done
