# Zenvora API (Rust). Build from the repository root:
#   docker build -f deploy/api.Dockerfile -t zenvora-api .
# Uses the committed sqlx offline data (apps/api/.sqlx), so no database is
# needed at build time. On Linux, native-tls links the system OpenSSL.

FROM rust:1-bookworm AS build
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY shared ./shared
COPY apps/api ./apps/api
WORKDIR /src/apps/api
# The Windows-only dlltool setting lives in the repository's .cargo/config.toml,
# which is not copied here.
ENV SQLX_OFFLINE=true
RUN cargo build --release --locked --bin zenvora-api -p zenvora-api \
 && cargo build --release --locked -p zenvora-migrate \
 && strip target/release/zenvora-api target/release/zenvora-migrate

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 tzdata curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app zenvora
WORKDIR /app
COPY --from=build /src/apps/api/target/release/zenvora-api /usr/local/bin/zenvora-api
COPY --from=build /src/apps/api/target/release/zenvora-migrate /usr/local/bin/zenvora-migrate
USER zenvora
ENV APP_ENV=production \
    API_HOST=0.0.0.0 \
    API_PORT=8080 \
    LOG_FORMAT=json \
    TRUST_PROXY=true \
    COOKIE_SECURE=true
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --retries=3 CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1
# Migrations run on startup too; zenvora-migrate is there for release jobs.
CMD ["zenvora-api"]
