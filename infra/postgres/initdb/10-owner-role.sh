#!/bin/sh
# Runs once, when the Postgres container starts on an empty volume: creates the owner role, which
# owns the database and runs migrations (`db:deploy`), so the superuser is never used again. The
# app role is created by `db:deploy`. For a database made before this script, run `db:roles`.
# See README "Database roles".
set -eu

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
    --set owner="${POSTGRES_OWNER_USER:-paperless_owner}" \
    --set password="${POSTGRES_OWNER_PASSWORD:?set POSTGRES_OWNER_PASSWORD}" \
    --set database="$POSTGRES_DB" <<'SQL'
CREATE ROLE :"owner" WITH LOGIN CREATEROLE PASSWORD :'password';
ALTER DATABASE :"database" OWNER TO :"owner";
ALTER SCHEMA public OWNER TO :"owner";
SQL
