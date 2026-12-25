# Running Paperless in production

How to operate this folder on the server. The main README's [Deploying to a server](../../README.md#deploying-to-a-server) explains the why; this is the what to run. Every command runs from `infra/production` unless it says otherwise.

## What's here

| Path                                   | What it is                                                                                                                               |
| -------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `compose.sh`                           | Runs `docker compose` on one project (`database`, `storage`, `auxiliaries`, `proxy`, `app`) with its env file, or on `all` in order.     |
| `database/docker-compose.yml`          | PostgreSQL (`paperless-database`). Started first; left running across deploys.                                                           |
| `database/.env`                        | The database users' passwords: `migration_user` and `app_user`, and the superuser's until the database is set up.                        |
| `storage/docker-compose.yml`           | RustFS (`paperless-storage`), holding every document. Left running across deploys.                                                       |
| `auxiliaries/docker-compose.yml`       | ClamAV (`paperless-auxiliaries`). Left running across deploys, since loading its signatures takes minutes.                               |
| `proxy/docker-compose.yml`             | Traefik, its read-only Docker API proxy and the maintenance page (`paperless-proxy`). Left running across deploys.                       |
| `proxy/maintenance/`, `proxy/dynamic/` | The maintenance page and its nginx config; the Traefik routes that show it (see [The maintenance page](#the-maintenance-page)).          |
| `docker-compose.yml`                   | The app's project (`paperless-production`): the app, queue worker, scheduler, Reverb and backups, the only containers a deploy replaces. |
| `.env`                                 | The settings of every project but the database's. Holds `app_user`'s password, never the superuser's or `migration_user`'s.              |
| `lib.sh`                               | What `compose.sh`, `deploy.sh` and `restore.sh` share: the projects' order, the `paperless` network, starting the database.              |
| `deploy.sh`, `restore.sh`              | Deploy a published image; restore a backup.                                                                                              |
| `maintenance.sh`                       | Puts the maintenance page up or takes it down: `on`, `off`, `status`.                                                                    |
| `backup/`                              | The nightly backup container.                                                                                                            |
| `../postgres/create-users.sh`          | Creates and refreshes the two database users. Postgres runs it on a new volume; `deploy.sh` and `restore.sh` run it every time.          |

How the projects fit together, and the `paperless` and `paperless-database` networks between them, is in [`../README.md`](../README.md#the-projects).

## The database users

The database is `paperless`, and the three logins have fixed names: only their passwords come from `database/.env`.

| Login            | Password (`database/.env`)             | Used by                                                     | Can                                                                                                                                                                                                                                                                    |
| ---------------- | -------------------------------------- | ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `paperless`      | `POSTGRES_PASSWORD`, only until set up | Only the users script, through the container's socket       | Everything (the superuser).                                                                                                                                                                                                                                            |
| `migration_user` | `MIGRATION_USER_PASSWORD`              | Migrations, `db:grants`, `db:seed permissions` and restores | Owns every table: create, alter, drop, truncate. No limits.                                                                                                                                                                                                            |
| `app_user`       | `APP_USER_PASSWORD`, also in `.env`    | The app, queue worker, scheduler, Reverb and nightly dumps  | Read every table. Add, change and delete rows in the rest, but only add to the audit tables and only read `migrations` (`db:grants`). Owns nothing. Its statements time out after 30s, locks after 5s, idle transactions after 60s, and it has at most 50 connections. |

From another container on the `paperless-database` network, the host is `postgres` and the port 5432: `postgres://app_user:<password>@postgres:5432/paperless`.

New tables give `app_user` only `SELECT`, through default privileges for whatever `migration_user` creates. `db:grants`, run as `migration_user` after every migration (`deploy.sh`, `restore.sh`, `setup:fresh:dev`, `scripts/migrate.sh`), gives it the rest table by table, then checks every table and fails, naming it, where `app_user`'s privileges differ. A table the superuser created is one it can't fix, so anything that creates tables runs as `migration_user`. Never migrate or restore as the superuser.

## Setting up the database

Do this once per server, before the first deploy. `deploy.sh` would start the database by itself, but setting it up first lets you check it on its own.

1. **Make the passwords.** This writes `database/.env` with three random hex passwords, readable only by you, without printing them:

    ```bash
    (umask 077 && printf 'POSTGRES_PASSWORD=%s\nMIGRATION_USER_PASSWORD=%s\nAPP_USER_PASSWORD=%s\n' \
        "$(openssl rand -hex 32)" "$(openssl rand -hex 32)" "$(openssl rand -hex 32)" > database/.env)
    ```

    On a server that ran Paperless before the database had its own project, leave `POSTGRES_PASSWORD` out: its volume already exists (see [Moving an older server](#moving-an-older-server-to-the-separate-database)).

2. **Give the app `app_user`'s password.** Copy `.env.example` to `.env` if you haven't, then copy the password across:

    ```bash
    sed -i "s/^APP_USER_PASSWORD=.*/$(grep '^APP_USER_PASSWORD=' database/.env)/" .env
    ```

3. **Start it.** On a new volume, Postgres runs the users script during its first start, which creates `migration_user` and `app_user`:

    ```bash
    ./compose.sh database up -d --wait
    ```

4. **Check it:**

    ```bash
    ./compose.sh database ps    # postgres: healthy
    ./compose.sh database exec postgres psql -U paperless paperless \
        -c "select rolname from pg_roles where rolname in ('migration_user', 'app_user')" \
        -c "select pg_get_userbyid(datdba) as owner from pg_database where datname = current_database()"
    docker run --rm --network paperless-database postgres:19.0-alpine pg_isready -h postgres -U app_user
    ```

    You should see both users, `migration_user` as the owner, and `accepting connections` from another container on the database's network, as the app's services will connect.

5. **Remove the superuser's password.** It was only needed to create the volume: Postgres starts without it, and the users script, which `deploy.sh` and `restore.sh` run every time, logs in through the container's socket, which asks for none. Save it in your password manager, then:

    ```bash
    sed -i '/^POSTGRES_PASSWORD=/d' database/.env
    ./compose.sh database up -d --wait    # recreated without it; the data stays
    ```

    This only takes it off the disk: the `paperless` login still has that password. You need one again only to create a new volume (a new server, or a major PostgreSQL upgrade), and any new one will do.

The database stays empty until the first deploy migrates it. If step 3 fails, `./compose.sh database logs postgres` shows why, usually a password missing from `database/.env`. Fix it, then `./compose.sh database down -v` (the volume is still empty) and start again: Postgres runs the users script only on a new volume.

Keep a copy of `database/.env` somewhere safe too: every deploy and restore reads `MIGRATION_USER_PASSWORD` from it. If it's lost, write new passwords into it and follow [Changing a database password](#changing-a-database-password); `psql` inside the container needs none, so you can't lock yourself out.

## Setting up a new server

```bash
git clone <this repository> paperless && cd paperless/infra/production
cp .env.example .env                     # every value
# then the database, as above
./deploy.sh deploy-2026-12-09            # starts the database, makes the users, migrates, starts the rest
docker compose run --rm app setup:fresh:prod you@example.com --name "Your Name"
docker compose run --rm app mail:test you@example.com
```

Before the first deploy, see the main README's [Before you start](../../README.md#before-you-start) (DNS, the image registry, Resend) and the firewall below.

## Deploying

From your machine, tag a commit and wait for the **Publish** workflow to go green:

```bash
git tag deploy-2026-12-09 && git push origin deploy-2026-12-09
```

Then on the server:

```bash
cd paperless && git pull && infra/production/deploy.sh deploy-2026-12-09
```

`deploy.sh`, in order:

1. Pulls the image (or builds it with `BUILD_LOCALLY=1`).
2. Creates the `paperless` network if it's missing, then starts the other projects in order: the database (waiting until it's healthy, then running the users script), storage, auxiliaries and the proxy. Those already running are left alone unless `git pull` changed their settings or image.
3. Puts up the maintenance page, and stops the queue worker and scheduler (giving running jobs a minute), so no old code writes while the schema changes.
4. Migrates, checks `app_user`'s grants and seeds the permissions as `migration_user`. (`--force` on `migrate` and `db:seed` only skips their "this is production, are you sure?" prompt.)
5. Replaces the app's containers and waits until they're healthy, takes the page down, then records the tag as `IMAGE_TAG` in `.env`.

If anything fails, the maintenance page stays up, since the previous version can't be trusted on a half-migrated schema; migrations that finished before the failure stay. Fix it and deploy again, or `./maintenance.sh off` to let people back in. To go back to an earlier build: `./deploy.sh deploy-<an earlier day>`.

## The maintenance page

A static page (`proxy/maintenance/maintenance.html`), served by a small unprivileged nginx in the proxy project with a `503` and `Retry-After`, so it keeps serving while the app's containers are replaced and needs neither the app nor the database. Traefik shows it:

- **While maintenance is on:** `maintenance.sh on` copies `proxy/maintenance/maintenance.yml` into `proxy/dynamic/`, which Traefik watches; that router outranks every other and sends the platform, every organization and `ws.` to the page. Storage (`s3.`) carries on, since the app reaches it through Traefik and setup steps run while the page is up still need it. `deploy.sh` and `restore.sh` switch it on and off themselves.
- **Whenever the app is down:** the app's router comes from its container's labels, so it's there only while a healthy app container is. `proxy/dynamic/fallback.yml`, the lowest-priority router, catches every request when it isn't (stopped, starting, unhealthy), and its `app-down` middleware turns the app's gateway errors (`502`, `504`) into the page too. The app's own `503`s pass through.

```bash
./maintenance.sh on        # for work by hand: a Postgres upgrade, migrations run yourself
./maintenance.sh status    # whether it's switched on, and whether the page is what people see
./maintenance.sh off
```

`on` and `off` wait up to 20 seconds for Traefik to show or drop the page, asking through Traefik on the server itself. The page reloads itself every 30 seconds, so people come back to the app on their own.

**What it doesn't do:** platform admins are kept out too (an in-app maintenance mode that lets them through is on the roadmap), and the storage webhook reaches the app directly, not through Traefik, so an upload finished while the app is down waits for the stale-upload check (`CheckStaleUploads`).

## Day-to-day commands

```bash
./compose.sh all ps                         # every project
docker compose logs -f app                  # the app's project: or queue, scheduler, reverb, backup
docker compose exec app sh -c 'tail -n 50 storage/logs/*.log'   # warnings and errors kept on disk (JSON), per service
docker compose exec scheduler /app/paperless logs:drain   # copy them to logs/<service>/ in the bucket now (otherwise every 15 minutes)
./compose.sh proxy logs -f traefik          # another project: database, storage, auxiliaries, proxy
./compose.sh storage restart                # one project, leaving the others running
docker compose run --rm app <command>       # an app command, as app_user (feature:list, user:create, ...)
docker compose exec backup backup           # a backup now
```

`docker compose` on its own, from `infra/production`, is the app's project; `./compose.sh app …` is the same. Restarting storage interrupts uploads and downloads for a moment, and restarting the proxy every request. Uploads whose notification doesn't reach the app while it's down are finished later by the stale-upload check (`CheckStaleUploads`).

### Getting into the database

```bash
./compose.sh database exec postgres psql -U app_user paperless        # what the app sees
./compose.sh database exec postgres psql -U migration_user paperless  # to change tables by hand
./compose.sh database exec postgres psql -U paperless paperless       # the superuser, rarely
```

Inside the container no password is asked (Postgres trusts its own socket); from other containers every login needs its password. A table you create by hand, as `migration_user`, gives `app_user` only `SELECT` until `db:grants` runs (every deploy, or `docker compose run --rm --no-deps -e DATABASE_URL app db:grants` as `migration_user`); create none as the superuser.

### Changing a database password

1. Change it in `database/.env`. For `app_user`, also change `APP_USER_PASSWORD` in `.env` to match.
2. Run the users script, which sets both users' passwords from `database/.env`:

    ```bash
    ./compose.sh database up -d    # so the container has the new values
    ./compose.sh database exec postgres /docker-entrypoint-initdb.d/create-users.sh
    docker compose up -d                                   # the app's services reconnect with app_user's new password
    ```

The superuser's password is set only when the volume is created, and needn't stay in `database/.env`. To change it: `./compose.sh database exec postgres psql -U paperless paperless -c "ALTER ROLE paperless PASSWORD '<new>'"`.

### Restarting or upgrading PostgreSQL

`./compose.sh database restart` restarts it; the app's services reconnect by themselves. A new minor version needs only its tag changed (`postgres:19.0-alpine` to `19.1-alpine`, here, in the backup image and in CI), then `./compose.sh database pull && ./compose.sh database up -d`. A new major version (20) can't read 19's data directory: dump, start a new volume and restore (see Restoring), and rehearse it first.

## Backups and restoring

Nightly backups are set up with `BACKUP_*` in `.env`; see the main README's [Backups and restoring](../../README.md#backups-and-restoring) for the R2 setup and protecting the repository.

```bash
./restore.sh deploy-2026-12-09                 # the latest snapshot, then start everything
./restore.sh deploy-2026-12-09 1a2b3c4d        # a particular snapshot (docker compose run --rm --no-deps backup restic snapshots)
REHEARSAL=1 ./restore.sh deploy-2026-12-09     # a rehearsal on another machine
BUILD_LOCALLY=1 ./restore.sh deploy-2026-12-09 # build that tag here instead of pulling it, as deploy.sh can
```

`restore.sh` stops everything that writes, starts the database, runs the users script, then restores as `migration_user`: it drops and recreates the `public` schema and restores into it, so the tables are `migration_user`'s and `app_user` can use them straight away. Then it refills the bucket, migrates, starts the stack and checks storage and signed copies. It asks you to type `restore` first, outside a rehearsal. On a machine where something else holds port 80, set `PROXY_HTTP_PORT` to move Traefik's HTTP port (`proxy/docker-compose.yml`).

## Moving an older server to the separate database

A server set up before the database had its own project runs Postgres inside `docker-compose.yml` as the superuser. To move it:

1. Take a backup: `docker compose exec backup backup`.
2. `git pull`.
3. Create `database/.env` from `database/.env.example`, with new `MIGRATION_USER_PASSWORD` and `APP_USER_PASSWORD`. Leave `POSTGRES_PASSWORD` out: the volume already exists, so nothing needs it. Keep the old one in your password manager, since the `paperless` login still has it.
4. In `.env`, replace `POSTGRES_PASSWORD` with `APP_USER_PASSWORD`, the same value as in `database/.env`.
5. Run `./deploy.sh` with the current tag.

`deploy.sh` stops the old Postgres container before starting the new project on the same volume (`paperless-production_postgres-data`), since two servers on one data directory would corrupt it. The users script then creates both users and hands every existing table to `migration_user` before migrating. Compose warns once that the volume wasn't created by the database project; that's expected.

## Server firewall

The stack needs only three inbound ports. Close everything else.

| Port | Protocol | From                    | Why                                                                                 |
| ---- | -------- | ----------------------- | ----------------------------------------------------------------------------------- |
| 443  | TCP      | Anyone                  | Traefik: the app, every organization's subdomain, `ws.` (Reverb) and `s3.` (RustFS) |
| 80   | TCP      | Anyone                  | Traefik only redirects it to HTTPS. Optional, but without it `http://` links fail   |
| 22   | TCP      | Your own addresses only | SSH, for deploys and the RustFS console tunnel                                      |

Nothing else needs to be reachable from outside:

- **Let's Encrypt** proves the domain through Cloudflare's DNS API, not through an inbound connection, so port 80 isn't needed for certificates.
- **The app, the queue worker, the scheduler, Reverb, RustFS and ClamAV** talk to each other on the shared `paperless` network, and to PostgreSQL on the internal `paperless-database` network, which has no internet access. None of them publishes a port.
- **The RustFS console** (9001) listens only on the server's loopback. Reach it through SSH: `ssh -L 9001:127.0.0.1:9001 server`, then open `http://localhost:9001`.
- **HTTP/3 isn't enabled**, so UDP 443 can stay closed.

### Outbound

Leave outbound traffic open, or allow at least:

- HTTPS (443) to Resend (email), Cloudflare's API and Let's Encrypt (certificates), and Docker Hub and your Git host (deploys).
- DNS (53, UDP and TCP) to `1.1.1.1` and `1.0.0.1`, which Traefik queries to confirm the certificate challenge.

### With ufw

```bash
sudo ufw default deny incoming
sudo ufw default allow outgoing
sudo ufw allow from <your-ip> to any port 22 proto tcp
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw enable
```

Add the SSH rule before `ufw enable`, or you'll lock yourself out.

**Docker bypasses ufw.** Ports a container publishes go into iptables ahead of ufw's rules, so ufw can't close them. This stack publishes only 80 and 443 on all interfaces, plus 9001 on loopback, so the result is the same here. But never count on ufw to hide a port added to `docker-compose.yml`. Bind it to `127.0.0.1` instead, as the RustFS console is. A cloud provider's firewall, such as a Hetzner or DigitalOcean firewall or an AWS security group, sits outside the server and does cover Docker's ports, so it's the safer place for these rules.
