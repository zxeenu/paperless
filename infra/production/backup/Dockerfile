# Nightly backups: pg_dump, a mirror of the bucket, both into one encrypted restic snapshot.
# Built from the same Postgres image as the database, so pg_dump and pg_restore always match it.
FROM postgres:17-alpine

RUN apk add --no-cache restic rclone curl jq tzdata

COPY --chmod=755 lib.sh /usr/local/lib/backup-lib.sh
COPY --chmod=755 backup.sh /usr/local/bin/backup
COPY --chmod=755 restore.sh /usr/local/bin/restore
COPY --chmod=755 schedule.sh /usr/local/bin/schedule

ENTRYPOINT []
CMD ["schedule"]
