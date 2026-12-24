#!/usr/bin/env bash
set -euo pipefail

# VIETQORA quick load benchmark with `oha` — LOCAL/STAGING FAKE DATA ONLY.
TARGET_URL="${TARGET_URL:-http://127.0.0.1:3000}"
OHA_DURATION="${OHA_DURATION:-10s}"
OHA_CONCURRENCY="${OHA_CONCURRENCY:-10}"

if [[ ! "$TARGET_URL" =~ ^http://(127\.0\.0\.1|localhost)(:[0-9]+)?(/.*)?$ ]]; then
  if [[ "${ALLOW_STAGING_LOADTEST:-0}" != "1" ]]; then
    echo "BLOCKED: oha_quick.sh chi duoc phep chay tren localhost/127.0.0.1 (hoac staging voi ALLOW_STAGING_LOADTEST=1)." >&2
    exit 2
  fi
fi

if ! command -v oha >/dev/null 2>&1; then
  echo "ERROR: oha not installed. Run: cargo install --locked oha" >&2
  exit 1
fi

echo "==> [oha] Benchmarking ${TARGET_URL}/health (${OHA_DURATION}, c=${OHA_CONCURRENCY})..."
oha -z "$OHA_DURATION" -c "$OHA_CONCURRENCY" --no-tui "${TARGET_URL}/health"
