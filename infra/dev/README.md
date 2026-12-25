# Local development infrastructure

The containers Paperless needs on your machine: PostgreSQL, RustFS (storage), ClamAV (malware scanning), Mailpit (email) and Traefik (HTTPS on `*.paperless.localhost`). The app itself runs on your machine with `laravel dev`, not in a container. Commands run from the repository root. How the projects, networks and database users fit together is in [`../README.md`](../README.md); for the server, see [`../production/README.md`](../production/README.md).

## What's here

| Path                            | What it is                                                                                                                                              |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `compose.sh`                    | Runs `docker compose` on one project (`database`, `storage`, `auxiliaries`, `proxy`, `app`) or on `all` in order.                                       |
| `database/`                     | PostgreSQL, on `127.0.0.1:5433`.                                                                                                                        |
| `storage/`                      | RustFS: the API on `127.0.0.1:9002`, the console on `9003`.                                                                                             |
| `auxiliaries/`                  | ClamAV on `127.0.0.1:3310` and Mailpit on `http://localhost:8025`.                                                                                      |
| `proxy/`                        | Traefik on `127.0.0.1:443`. `dynamic.yml` routes to `laravel dev`'s processes and to RustFS; `certs/` holds the certificate `laravel dev:certs` writes. |
| `backup-storage/`               | A second RustFS standing in for R2, for [rehearsing backups](#rehearsing-backups-locally). Not part of `all`.                                           |
| `docker-compose.yml`            | The app's project: only a `migrate` service, behind the `migrate` profile.                                                                              |
| `.env`                          | Every project's settings: the database's three passwords, RustFS's keys, ports. Copied from `.env.example`.                                             |
| `setup-local-database-users.sh` | Points the root `.env` at the two database users and makes them (below).                                                                                |

## The database users

The two users' names are fixed; only their passwords come from `infra/dev/.env`. The superuser and the database are named by `POSTGRES_USER` and `POSTGRES_DB` (`paperless` in the example). From your machine, the host is `localhost` and the port `POSTGRES_PORT` (5433).

| Login            | Password (`infra/dev/.env`) | In the root `.env`                           |
| ---------------- | --------------------------- | -------------------------------------------- |
| `paperless`      | `POSTGRES_PASSWORD`         | `TEST_DATABASE_URL`, if you test on Postgres |
| `migration_user` | `MIGRATION_USER_PASSWORD`   | `MIGRATION_DATABASE_URL`                     |
| `app_user`       | `APP_USER_PASSWORD`         | `DATABASE_URL`                               |

The superuser's password is only needed to create a new volume and for tests on Postgres. If you run tests on SQLite (the default), you can delete it from `infra/dev/.env` once the database is set up, as in production; put it back before `infra/dev/compose.sh all down -v` and starting again, since a new volume needs one.

## Setting up from scratch

1. Copy both env files and give the database's three logins passwords in `infra/dev/.env` (`POSTGRES_PASSWORD`, `MIGRATION_USER_PASSWORD`, `APP_USER_PASSWORD`). Use hex, since they go into URLs: `openssl rand -hex 16`. Or leave the two users' passwords out and step 3 makes them.

    ```bash
    cp .env.example .env
    cp infra/dev/.env.example infra/dev/.env
    ```

2. Make the certificate, before Traefik starts, so it picks it up:

    ```bash
    laravel dev:certs
    ```

3. Point `.env` at the users and start PostgreSQL. Run this before starting the rest: on a new volume Postgres runs the users script on its first start, which fails without the passwords.

    ```bash
    infra/dev/setup-local-database-users.sh
    ```

    It adds the two users' passwords to `infra/dev/.env` if they're missing (keeping any you set), points `.env`'s `DATABASE_URL` at `app_user` and sets `MIGRATION_DATABASE_URL` to `migration_user`, then starts Postgres and runs the users script. It backs both env files up to a temporary folder first, prints no passwords, and is safe to run again.

4. Start the rest and fill the database:

    ```bash
    infra/dev/compose.sh all up -d
    laravel setup:fresh:dev
    ```

    `setup:fresh:dev` migrates and seeds the permissions as `migration_user`, then creates the organizations and accounts as `app_user`. Every account's password is `password`; the main README's [Setting Up](../../README.md#setting-up) lists them.

5. Run the app with `laravel dev` and open `https://paperless.localhost`.

## Starting again

```bash
infra/dev/compose.sh all down -v   # removes the containers and their volumes: the database, stored files and ClamAV's signatures
infra/dev/setup-local-database-users.sh
infra/dev/compose.sh all up -d
laravel setup:fresh:dev
```

Without `-v`, `down` keeps the data. One project at a time works the same way: `infra/dev/compose.sh database down -v` empties only the database. To empty only the database and keep its container: `scripts/migrate.sh migrate:fresh`, then `laravel setup:fresh:dev`.

## Migrating

```bash
scripts/migrate.sh                    # migrate, as migration_user
scripts/migrate.sh migrate:fresh      # any command: migrate:status, db:seed permissions, ...
infra/dev/compose.sh app --profile migrate run --rm --build migrate   # from the production image
```

`scripts/migrate.sh` runs the command with `MIGRATION_DATABASE_URL` from `.env`, and after a `migrate` command runs `db:grants`, which gives `app_user` its share of new tables (only `SELECT` until then). The `migrate` service builds the production image (a release build, so slow the first time) and migrates as `migration_user` on the database's network, the way production does; pass a command after `migrate` to run something else, such as `migrate:status`, and run `db:grants` with it after migrating.

`laravel migrate` on its own runs as `app_user`, which can't create tables, so it fails with "permission denied for schema public".

## Rehearsing backups locally

The production stack's `backup` container writes an encrypted restic repository to R2. To rehearse a backup and a restore without the real bucket, `backup-storage/` runs a second RustFS, with its own keys and volume, as the repository's bucket. The production database and storage run beside the development stack (their names, networks, volumes and ports don't clash), without the app or Traefik.

1. Write `infra/production/.env.rehearsal` and `infra/production/database/.env.rehearsal` (both ignored by git) with generated values: what `.env.example` and `database/.env.example` ask for, `RUSTFS_NOTIFY_ENABLE=false` (no app to notify), dummies for the app project's other required settings (`IMAGE_TAG`, `APP_KEY`, `RESEND_API_KEY` and the like), and the stand-in's own keys:

    ```bash
    BACKUP_STORAGE_ACCESS_KEY=<generated>
    BACKUP_STORAGE_SECRET_KEY=<generated>
    BACKUP_STORAGE_PORT=9005            # 9000 is often taken
    BACKUP_STORAGE_CONSOLE_PORT=9006
    BACKUP_REPOSITORY=s3:http://host.docker.internal:9005/paperless-backups
    BACKUP_ACCESS_KEY_ID=<BACKUP_STORAGE_ACCESS_KEY>
    BACKUP_SECRET_ACCESS_KEY=<BACKUP_STORAGE_SECRET_KEY>
    BACKUP_PASSWORD=<generated>
    ```

2. Start the stand-in with that file, then the production database and storage (from `infra/production`, with `docker network create --subnet 172.30.0.0/24 paperless` first if it's missing):

    ```bash
    docker compose --env-file infra/production/.env.rehearsal -f infra/dev/backup-storage/docker-compose.yml up -d
    docker compose --env-file database/.env.rehearsal -f database/docker-compose.yml up -d --wait
    docker compose --env-file database/.env.rehearsal -f database/docker-compose.yml exec -T postgres /docker-entrypoint-initdb.d/create-users.sh
    docker compose --env-file .env.rehearsal -f storage/docker-compose.yml up -d --wait
    ```

    Keep the stand-in off the `paperless` network: its service is also called `rustfs`, so the backup's requests would go to either server. Containers reach it as `host.docker.internal`, which Docker Desktop provides; with Docker Engine on Linux, give `backup` `extra_hosts: ["host.docker.internal:host-gateway"]` in an override file and set `BACKUP_STORAGE_HOST` to the bridge's address (`ip -4 addr show docker0`).

3. Give them something to back up: the development database (`docker exec paperless-postgres pg_dump -U migration_user --format=custom paperless | docker exec -i paperless-database-postgres-1 pg_restore -U migration_user --no-owner -d paperless`) and a copy of the `paperless_rustfs-data` volume without `.rustfs.sys/config`, which holds the development keys.
4. Back up with `docker compose --env-file .env.rehearsal run --rm --no-deps backup backup`. restic creates the repository and its bucket the first time.
5. Take both down with `down -v`, start them again empty, and restore as `migration_user`: `docker compose --env-file .env.rehearsal run --rm --no-deps -e PGUSER=migration_user -e PGPASSWORD backup restore latest`, with `PGPASSWORD` from `database/.env.rehearsal`. Compare each table's rows and `rclone md5sum` of the bucket with the same taken before the backup.

A restored database has no grants until `db:grants` runs, as `restore.sh` does after migrating, so recording the next backup in `backups` is refused until then. `REHEARSAL=1 ./restore.sh <tag>` rehearses the rest (migrations, the app, `storage:audit` and `signing:check`): it needs an app image for `<tag>` and Traefik's ports, so stop the development proxy first.

### `restore.sh` itself, locally

Rehearsed on 2026-12-26: from empty volumes to a restored, migrated and checked app in 28 to 40 seconds (restore 2 to 3s, migrations and setup 2s, the app starting 11s, `storage:audit` and `signing:check` 1s), every file's checksum and every table's rows matching (bar the migrations that ran since, and a session). After steps 1 to 4 above, with both stores taken down again:

1. Copy the rehearsal files in as `infra/production/.env` and `database/.env` for the run (the script reads those), adding `ACME_EMAIL` and `CLOUDFLARE_DNS_API_TOKEN` dummies (Traefik's certificate requests fail and it serves its own certificate). Delete both copies afterwards, so the folder never looks set up.
2. Export what differs on this machine rather than editing those files:
    - `RUSTFS_NOTIFY_ENABLE=true`: `setup` configures upload notifications, which fails without them (the data-only rehearsal had them off).
    - `PROXY_HTTP_PORT=18080` if something else (Apache, the development proxy) holds port 80; stop the development proxy anyway, which holds 443.
    - `COMPOSE_FILE=docker-compose.yml:<override>`, with an override giving `app` `AWS_ENDPOINT_URL_S3: http://rustfs:9000`: without a trusted certificate the app can't reach storage through `https://s3.DOMAIN`.
3. `REHEARSAL=1 BUILD_LOCALLY=1 ./restore.sh <tag>`, which builds the image (the first build takes a while; nothing is published to pull yet).

On Docker Desktop the maintenance page stays up after `maintenance_off`: the host's deletion of `proxy/dynamic/maintenance.yml` never reaches Traefik's file watcher. Touching the folder from inside a container (`docker run --rm -v "$PWD/proxy/dynamic:/d" alpine touch /d/fallback.yml`) or restarting Traefik clears it. Docker Engine on Linux, as on the server, sees the deletion.

Take it all down afterwards with `down -v` on each, including the stand-in, whose data lives in the `paperless-dev_backup-storage-data` volume.

## Day to day

```bash
infra/dev/compose.sh all ps                    # what's running
infra/dev/compose.sh storage restart           # one project, leaving the others running
infra/dev/compose.sh database logs -f          # or storage, auxiliaries, proxy
infra/dev/compose.sh database exec postgres psql -U app_user paperless         # what the app sees
infra/dev/compose.sh database exec postgres psql -U migration_user paperless   # to change tables by hand
```

Inside the container `psql` asks for no password. After changing a password in `infra/dev/.env`, run `infra/dev/setup-local-database-users.sh` again, which updates `.env` and the users to match.

The main README's [Local URLs](../../README.md#local-urls) lists every address, and its Troubleshooting covers certificate warnings, `502`s and storage that can't be reached.
