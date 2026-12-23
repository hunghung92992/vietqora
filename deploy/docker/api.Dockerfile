# syntax=docker/dockerfile:1.7
# VIETQORA v3.0-RS — Multi-stage production Dockerfile for vietqora-api (non-root)

FROM rust:1.88-slim-bookworm AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config ca-certificates \
  && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY data ./data
COPY docs/templates/iqc_raw ./docs/templates/iqc_raw

RUN cargo build --release --locked -p vietqora-api --bin vietqora-api \
  && strip /app/target/release/vietqora-api

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/* \
  && groupadd --gid 10001 vietqora \
  && useradd --uid 10001 --gid 10001 --shell /usr/sbin/nologin --no-create-home vietqora

COPY --from=builder /app/target/release/vietqora-api /usr/local/bin/vietqora-api

ENV APP_ENV=production \
    APP_HOST=0.0.0.0 \
    APP_PORT=3000 \
    RUST_LOG=info,vietqora_api=info

USER 10001:10001
EXPOSE 3000

HEALTHCHECK --interval=15s --timeout=5s --start-period=15s --retries=3 \
  CMD curl -fsS http://127.0.0.1:3000/health >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/vietqora-api"]
