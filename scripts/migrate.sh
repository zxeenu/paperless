#!/bin/sh
# Runs an app command as migration_user (MIGRATION_DATABASE_URL in .env), which owns every table,
# instead of app_user, which the app runs as and can't change tables. Migrating as the superuser
# would leave new tables without app_user's grants. See README "Database users".
#
#   scripts/migrate.sh                    # migrate
#   scripts/migrate.sh migrate:fresh      # drop everything and migrate again
#   scripts/migrate.sh migrate:status     # or any other command
set -eu
cd "$(dirname "$0")/.."

url=$(sed -n 's/^MIGRATION_DATABASE_URL=//p' .env | tail -n 1 | sed 's/^"\(.*\)"$/\1/')
if [ -z "$url" ]; then
    echo "Set MIGRATION_DATABASE_URL in .env (see .env.example and README \"Database users\")." >&2
    exit 1
fi
[ $# -gt 0 ] || set -- migrate

if command -v laravel >/dev/null 2>&1; then
    DATABASE_URL="$url" exec laravel "$@"
else
    DATABASE_URL="$url" exec cargo run --quiet -- "$@"
fi
