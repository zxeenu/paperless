#!/bin/sh
# Creates Paperless's two database users, as the superuser. Safe to run again: it resets both
# passwords, hands over anything the superuser created since and re-applies the grants.
#
# - migration_user owns the database, its public schema and everything in it, so migrations and
#   restores run as it. Only an owner can alter or drop a table, so ownership is what gives it
#   everything (triggers, TRUNCATE and the rest), and tables it creates later are its own.
# - app_user is what the app, queue, scheduler, Reverb and backups log in as. It owns nothing, so
#   it can't create, alter, drop or truncate a table. It can read every table, so backups can dump
#   it; what else it may do with each table (rows in most, only adding to audit tables) is set by
#   the app's db:grants, which runs as migration_user after every migration. Its statements, locks
#   and idle transactions time out and its connections are capped, so one slow query or stuck
#   transaction can't hold every request; migration_user has no limits, so long migrations finish.
#
# The two names are fixed; only their passwords come from the environment (MIGRATION_USER_PASSWORD
# and APP_USER_PASSWORD, hex since they go into URLs). Both Compose files mount this script into
# the Postgres container, which runs it on a new volume; run it again with
# `docker compose exec postgres /docker-entrypoint-initdb.d/create-users.sh`. It logs in as the
# superuser through the container's socket, which needs no password.
set -eu

psql --no-psqlrc --quiet -v ON_ERROR_STOP=1 --single-transaction \
    --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
    --set migration_user=migration_user \
    --set migration_password="${MIGRATION_USER_PASSWORD:?set MIGRATION_USER_PASSWORD}" \
    --set app_user=app_user \
    --set app_password="${APP_USER_PASSWORD:?set APP_USER_PASSWORD}" \
    --set database="$POSTGRES_DB" <<'SQL'
SELECT format('CREATE ROLE %I', name)
FROM (VALUES (:'migration_user'), (:'app_user')) users(name)
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = name)
\gexec
ALTER ROLE :"migration_user" WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD :'migration_password';
-- Four processes (app, queue, scheduler, Reverb) with pools of 10, and the backup's pg_dump, which
-- switches the timeouts off for its own session.
ALTER ROLE :"app_user" WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE CONNECTION LIMIT 50 PASSWORD :'app_password';
ALTER ROLE :"app_user" SET statement_timeout = '30s';
ALTER ROLE :"app_user" SET lock_timeout = '5s';
ALTER ROLE :"app_user" SET idle_in_transaction_session_timeout = '60s';

-- The migration user owns everything.
ALTER DATABASE :"database" OWNER TO :"migration_user";
ALTER SCHEMA public OWNER TO :"migration_user";

-- Tables take their own sequences and indexes with them; views and other sequences go one by one.
SELECT format('ALTER %s %s OWNER TO %I',
        CASE c.relkind WHEN 'v' THEN 'VIEW' WHEN 'm' THEN 'MATERIALIZED VIEW' WHEN 'S' THEN 'SEQUENCE' ELSE 'TABLE' END,
        c.oid::regclass, :'migration_user')
FROM pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE n.nspname = 'public'
    AND c.relkind IN ('r', 'p', 'v', 'm', 'S')
    AND pg_get_userbyid(c.relowner) <> :'migration_user'
    AND NOT EXISTS (
        SELECT 1 FROM pg_depend d
        WHERE d.classid = 'pg_class'::regclass AND d.objid = c.oid AND d.deptype IN ('a', 'i')
    )
\gexec

SELECT format('ALTER FUNCTION %s OWNER TO %I', p.oid::regprocedure, :'migration_user')
FROM pg_proc p
JOIN pg_namespace n ON n.oid = p.pronamespace
WHERE n.nspname = 'public' AND pg_get_userbyid(p.proowner) <> :'migration_user'
\gexec

SELECT format('ALTER TYPE %s OWNER TO %I', t.oid::regtype, :'migration_user')
FROM pg_type t
JOIN pg_namespace n ON n.oid = t.typnamespace
WHERE n.nspname = 'public' AND t.typtype IN ('e', 'd') AND pg_get_userbyid(t.typowner) <> :'migration_user'
\gexec

-- The app user reads every table, now and later; db:grants gives it the rest, table by table.
GRANT CONNECT ON DATABASE :"database" TO :"app_user";
GRANT USAGE ON SCHEMA public TO :"app_user";
GRANT SELECT ON ALL TABLES IN SCHEMA public TO :"app_user";
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO :"app_user";

-- On whatever the migration user creates later, by migrating or restoring, only reading until
-- db:grants runs, so a table it missed fails loudly rather than letting the app change audit
-- entries. Not tied to the public schema, so they still apply after a restore recreates it.
-- Earlier versions granted writes here too; revoke them first.
ALTER DEFAULT PRIVILEGES FOR ROLE :"migration_user" REVOKE INSERT, UPDATE, DELETE ON TABLES FROM :"app_user";
ALTER DEFAULT PRIVILEGES FOR ROLE :"migration_user" GRANT USAGE ON SCHEMAS TO :"app_user";
ALTER DEFAULT PRIVILEGES FOR ROLE :"migration_user" GRANT SELECT ON TABLES TO :"app_user";
ALTER DEFAULT PRIVILEGES FOR ROLE :"migration_user" GRANT USAGE, SELECT ON SEQUENCES TO :"app_user";
SQL

echo "migration_user owns $POSTGRES_DB; app_user can read it (run db:grants for the rest)."
