#!/bin/sh
# Runs an app command as migration_user (MIGRATION_DATABASE_URL in .env), which owns every table,
# instead of app_user, which the app runs as and can't change tables. After a migrate command it
# runs db:grants, since new tables give app_user only SELECT until then. See README "Database users".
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

run() {
    if command -v laravel >/dev/null 2>&1; then
        DATABASE_URL="$url" laravel "$@"
    else
        DATABASE_URL="$url" cargo run --quiet -- "$@"
    fi
}

run "$@"
case "$1" in
migrate | migrate:*) run db:grants ;;
esac
