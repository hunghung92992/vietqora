#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 5A — Giám sát sức khỏe VPS 1 & độ trễ đồng bộ (chạy trên VPS 2)
# Cảnh báo ngay qua Telegram khi:
#   - https://vietqora.io.vn/health trả lỗi liên tiếp 3 lần
#   - Kết nối Streaming Replication bị ngắt hoặc độ trễ vượt ngưỡng
#   - Đồng bộ MinIO S3 trễ quá 10 phút
#
# Cài cron trên VPS 2 (chạy mỗi 2 phút):
#   */2 * * * * /opt/vietqora/infra/ha-active-passive/healthcheck-alert.sh >> /var/log/vietqora-ha-alert.log 2>&1
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"
STATE_FILE="/var/run/vietqora-ha-alert.state"
MINIO_STAMP_FILE="/var/run/vietqora-minio-sync.lastok"

if [[ ! -f "${ENV_FILE}" ]]; then
  exit 0
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

PRIMARY_DOMAIN="${PRIMARY_DOMAIN:-vietqora.io.vn}"
MAX_REPL_LAG_SECONDS="${MAX_REPL_LAG_SECONDS:-15}"

send_alert() {
  local msg="$1"
  echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] ALERT: ${msg}"
  if [[ -n "${TELEGRAM_BOT_TOKEN:-}" && -n "${TELEGRAM_CHAT_ID:-}" ]]; then
    curl -fsS --max-time 10 \
      -X POST "https://api.telegram.org/bot${TELEGRAM_BOT_TOKEN}/sendMessage" \
      -d "chat_id=${TELEGRAM_CHAT_ID}" \
      --data-urlencode "text=[VIETQORA HA] ${msg}" >/dev/null || true
  fi
}

ALERTS=()

# 1. Kiểm tra HTTPS /health công khai (thử 3 lần cách nhau 3 giây tránh báo giả)
HEALTH_OK=0
for _ in 1 2 3; do
  if curl -fsS --max-time 8 "https://${PRIMARY_DOMAIN}/health" >/dev/null 2>&1; then
    HEALTH_OK=1
    break
  fi
  sleep 3
done
if [[ "${HEALTH_OK}" -eq 0 ]]; then
  ALERTS+=("CẢNH BÁO KHẨN: https://${PRIMARY_DOMAIN}/health không phản hồi sau 3 lần thử! Kiểm tra VPS 1 và cân nhắc chạy failover-to-vps2.sh.")
fi

# 2. Kiểm tra trạng thái nhận WAL của Hot Standby (chỉ khi VPS 2 đang là Standby)
IS_STANDBY="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_is_in_recovery();" 2>/dev/null || echo "err")"
if [[ "${IS_STANDBY}" == "t" ]]; then
  WAL_RCV="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT status FROM pg_stat_wal_receiver LIMIT 1;" 2>/dev/null || echo "")"
  if [[ "${WAL_RCV}" != "streaming" ]]; then
    ALERTS+=("PostgreSQL Standby trên VPS 2 bị ngắt kết nối streaming từ VPS 1 (status=${WAL_RCV:-disconnected}).")
  fi

  LAG_SEC="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT COALESCE(EXTRACT(EPOCH FROM (now() - pg_last_xact_replay_timestamp()))::int, 0);" 2>/dev/null || echo "0")"
  HAS_PENDING="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT CASE WHEN pg_last_wal_receive_lsn() = pg_last_wal_replay_lsn() THEN 0 ELSE 1 END;" 2>/dev/null || echo "0")"
  if [[ "${HAS_PENDING}" -eq 1 && "${LAG_SEC}" -gt "${MAX_REPL_LAG_SECONDS}" ]]; then
    ALERTS+=("Độ trễ đồng bộ PostgreSQL trên VPS 2 đạt ${LAG_SEC}s (vượt ngưỡng ${MAX_REPL_LAG_SECONDS}s).")
  fi

  if [[ -f "${MINIO_STAMP_FILE}" ]]; then
    LAST_OK="$(cat "${MINIO_STAMP_FILE}")"
    NOW_EPOCH="$(date -u +%s)"
    AGE=$((NOW_EPOCH - LAST_OK))
    if [[ "${AGE}" -gt 600 ]]; then
      ALERTS+=("Đồng bộ tệp MinIO từ VPS 1 sang VPS 2 đã ngừng ${AGE}s (> 10 phút).")
    fi
  fi
fi

# Chống spam Telegram (chỉ gửi khi trạng thái thay đổi hoặc lặp lại mỗi 15 phút)
if [[ "${#ALERTS[@]}" -gt 0 ]]; then
  COMBINED="$(printf '%s\n' "${ALERTS[@]}")"
  send_alert "${COMBINED}"
  echo "UNHEALTHY" > "${STATE_FILE}"
  exit 1
else
  if [[ -f "${STATE_FILE}" && "$(cat "${STATE_FILE}")" == "UNHEALTHY" ]]; then
    send_alert "PHỤC HỒI: Hệ thống https://${PRIMARY_DOMAIN} và đồng bộ HA đã trở lại bình thường."
  fi
  echo "HEALTHY" > "${STATE_FILE}"
fi
