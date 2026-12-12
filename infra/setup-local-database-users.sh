#!/bin/sh
# Switches local development to the two database users (README "Database users"): the app as
# app_user, migrations as migration_user. Safe to run again: passwords already in infra/.env are
# kept. Prints no secrets, and backs up both env files to a private temporary folder first.
#
#   infra/setup-local-database-users.sh
set -eu
cd "$(dirname "$0")/.."

for file in .env infra/.env; do
    [ -f "$file" ] || { echo "Copy $file.example to $file first (README \"Setting Up\")." >&2; exit 1; }
done

backups=$(mktemp -d "${TMPDIR:-/tmp}/paperless-env.XXXXXX")
chmod 700 "$backups"
cp .env "$backups/env" && cp infra/.env "$backups/infra-env"

# infra/.env: a password for each user, unless it has one.
for name in MIGRATION_USER_PASSWORD APP_USER_PASSWORD; do
    grep -q "^$name=" infra/.env || printf '%s=%s\n' "$name" "$(openssl rand -hex 16)" >> infra/.env
done

value() { sed -n "s/^$1=//p" infra/.env | tail -n 1; }
database=$(value POSTGRES_DB)
port=$(value POSTGRES_PORT)
port=${port:-5433}

# .env: the app as app_user, migrations as migration_user.
set_line() {
    grep -v "^$1=" .env > .env.tmp || true
    printf '%s=%s\n' "$1" "$2" >> .env.tmp
    mv .env.tmp .env
}
set_line DATABASE_URL "postgres://app_user:$(value APP_USER_PASSWORD)@localhost:$port/$database"
set_line MIGRATION_DATABASE_URL "postgres://migration_user:$(value MIGRATION_USER_PASSWORD)@localhost:$port/$database"

# Postgres again with the passwords and the users script (the data volume stays), then the script:
# it makes both users and hands every existing table to migration_user.
docker compose -f infra/docker-compose.yml up -d --wait postgres
docker compose -f infra/docker-compose.yml exec -T postgres /docker-entrypoint-initdb.d/create-users.sh

echo "Done: the app runs as app_user; migrate with scripts/migrate.sh. Env backups: $backups"
