# Nightly backups: pg_dump, a mirror of the bucket, both into one encrypted restic snapshot.
# Built from the same Postgres image as the database, so pg_dump and pg_restore always match it.
FROM postgres:19.0-alpine

RUN apk add --no-cache restic rclone curl jq tzdata \
    # The Postgres entrypoint's tool for dropping root, which this image never runs; its old Go
    # runtime is most of what an image scan finds here.
    && rm /usr/local/bin/gosu

COPY --chmod=755 lib.sh /usr/local/lib/backup-lib.sh
COPY --chmod=755 backup.sh /usr/local/bin/backup
COPY --chmod=755 restore.sh /usr/local/bin/restore
COPY --chmod=755 schedule.sh /usr/local/bin/schedule

# Runs as the image's own unprivileged postgres user. It writes only the staging area and
# restic's cache, both volumes, which take these folders' ownership when first created.
RUN mkdir -p /staging /cache/restic && chown -R postgres:postgres /staging /cache
ENV RESTIC_CACHE_DIR=/cache/restic
USER postgres

ENTRYPOINT []
CMD ["schedule"]
