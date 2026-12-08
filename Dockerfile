# Production image: one binary that serves the app, works the queue or runs Reverb, depending on
# its command. Build it through infra/production/docker-compose.yml, which passes the build args.

FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
# Vite bakes these into the bundle: browsers connect to Reverb with them.
ARG VITE_REVERB_APP_KEY
ARG VITE_REVERB_HOST
ARG VITE_REVERB_PORT=443
ARG VITE_REVERB_SCHEME=https
RUN npm run build

FROM rust:1.100-bookworm AS binary
WORKDIR /app
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/paperless /usr/local/bin/paperless

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app paperless
WORKDIR /app
COPY --from=binary /usr/local/bin/paperless /app/paperless
COPY --from=assets /app/public /app/public
COPY resources/views /app/resources/views
COPY resources/images /app/resources/images
RUN mkdir -p storage/app storage/logs && chown -R paperless:paperless /app/storage
USER paperless
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8000
EXPOSE 8000
ENTRYPOINT ["/app/paperless"]
