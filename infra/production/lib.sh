# Sourced by compose.sh, deploy.sh and restore.sh, from infra/production.

# The Compose projects, in the order they start: each one's dependencies come before it.
PROJECTS="database storage auxiliaries proxy app"

# `docker compose` on one project. The database reads database/.env; the others read .env here.
compose() {
    project=$1
    shift
    case $project in
        app) docker compose "$@" ;;
        database) docker compose -f database/docker-compose.yml "$@" ;;
        storage | auxiliaries | proxy) docker compose --env-file .env -f "$project/docker-compose.yml" "$@" ;;
        *)
            echo "No project called $project: one of $PROJECTS." >&2
            return 1
            ;;
    esac
}

# The network every project but the database's shares, made here rather than by one project so
# taking any project down leaves the others connected. Its subnet is the app's TRUSTED_PROXIES.
ensure_network() {
    docker network inspect paperless >/dev/null 2>&1 \
        || docker network create --subnet 172.30.0.0/24 paperless >/dev/null
}

# Starts everything the app needs, in order: the database (and its users), storage, ClamAV and
# Traefik. Containers already running are recreated only if their settings or image changed. ClamAV isn't waited for, since loading its
# signatures takes minutes; uploads wait for it instead.
start_dependencies() {
    ensure_network
    start_database
    compose storage up -d --wait
    compose auxiliaries up -d
    compose proxy up -d --wait
}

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

    compose database up -d --wait
    compose database exec -T postgres /docker-entrypoint-initdb.d/create-users.sh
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
