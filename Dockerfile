# Production image: one binary that serves the app, works the queue or runs Reverb, depending on
# its command. Nothing deployment-specific is built in, so one image runs on any domain: CI
# publishes it to GHCR when a deploy-* tag is pushed (.github/workflows/publish.yml).

# Exact versions, so a rebuild gets the same toolchains; update them on purpose (Node as in .nvmrc).
FROM node:26.14.0-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM rust:1.100.1-bookworm AS binary
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/paperless /usr/local/bin/paperless

FROM debian:bookworm-20261123-slim
# Debian's image is rebuilt about monthly; upgrade takes the security fixes since, which the
# image scan in publish.yml would otherwise fail on.
RUN apt-get update \
    && apt-get upgrade -y --no-install-recommends \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app paperless
WORKDIR /app
COPY --from=binary /usr/local/bin/paperless /app/paperless
COPY --from=assets /app/public /app/public
COPY resources/views /app/resources/views
COPY resources/images /app/resources/images
RUN mkdir -p storage/app storage/logs storage/seal && chown -R paperless:paperless /app/storage
USER paperless
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8000
EXPOSE 8000
ENTRYPOINT ["/app/paperless"]
