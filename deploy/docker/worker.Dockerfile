# syntax=docker/dockerfile:1.7
# VIETQORA v3.0-RS — Multi-stage production Dockerfile for vietqora-worker (non-root)

FROM rust:1.88-slim-bookworm AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config ca-certificates \
  && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY data ./data

RUN cargo build --release --locked -p vietqora-worker --bin vietqora-worker \
  && strip /app/target/release/vietqora-worker

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl openssl postgresql-client \
  && rm -rf /var/lib/apt/lists/* \
  && groupadd --gid 10001 vietqora \
  && useradd --uid 10001 --gid 10001 --shell /usr/sbin/nologin --no-create-home vietqora

COPY --from=builder /app/target/release/vietqora-worker /usr/local/bin/vietqora-worker
COPY deploy/scripts/backup.sh /usr/local/bin/vietqora-backup.sh
COPY deploy/scripts/restore_drill.sh /usr/local/bin/vietqora-restore-drill.sh
RUN chmod 0755 /usr/local/bin/vietqora-backup.sh /usr/local/bin/vietqora-restore-drill.sh

ENV RUST_LOG=info,vietqora_worker=info

USER 10001:10001

HEALTHCHECK --interval=60s --timeout=5s --start-period=10s --retries=3 \
  CMD /usr/local/bin/vietqora-worker --check-config >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/vietqora-worker"]
