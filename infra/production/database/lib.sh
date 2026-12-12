# Sourced by deploy.sh and restore.sh, from infra/production.

# Starts the database project, waits until it's healthy, and runs the users script, which makes
# sure both users exist with the passwords in database/.env, hands migration_user anything the
# superuser created and re-applies app_user's grants. The first time, it first stops the Postgres
# container the main project ran before the database had its own, since two servers on one data
# volume would corrupt it.
start_database() {
    old=$(docker ps -aq \
        --filter label=com.docker.compose.project=paperless-production \
        --filter label=com.docker.compose.service=postgres)
    if [ -n "$old" ]; then
        echo "Stopping the main project's old Postgres container; the database project takes over its volume."
        docker stop --time 60 $old >/dev/null
        docker rm $old >/dev/null
    fi

    docker compose -f database/docker-compose.yml up -d --wait
    docker compose -f database/docker-compose.yml exec -T postgres /docker-entrypoint-initdb.d/create-users.sh
}

# Exports DATABASE_URL as migration_user's, read from database/.env, for one
# `docker compose run -e DATABASE_URL ...`; never on the command line, where `ps` would show it.
use_migration_user() {
    password=$(sed -n 's/^MIGRATION_USER_PASSWORD=//p' database/.env)
    if [ -z "$password" ]; then
        echo "Set MIGRATION_USER_PASSWORD in database/.env; see README \"The database\"." >&2
        exit 1
    fi
    export DATABASE_URL="postgres://migration_user:$password@postgres:5432/paperless"
    export PGUSER=migration_user PGPASSWORD="$password"
}
