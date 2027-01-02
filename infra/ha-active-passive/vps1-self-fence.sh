#!/usr/bin/env bash
# =============================================================================
# TỰ CÔ LẬP CHỐNG SPLIT-BRAIN TRÊN VPS 1 (SELF-FENCING GUARD)
# Chạy khi VPS 1 vừa khởi động lại sau sự cố (systemd) và mỗi 1 phút (cron).
#
# Nguyên lý:
#   - Lấy Cloudflare DNS (CNAME của PRIMARY_DOMAIN) làm "nhân chứng thứ 3" (Witness).
#   - Nếu Cloudflare đang trỏ về Tunnel #2 (VPS 2 đang làm Active Primary):
#       -> VPS 1 TỰ ĐỘNG TẮT NGAY stack Active cũ của mình để chống Split-Brain 100%,
#          sẵn sàng cho VPS 2 tự động Failback đồng bộ ngược dữ liệu mới nhất về.
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"
LOCK_FILE="/var/lock/vietqora-vps1-fence.lock"

exec 9>"${LOCK_FILE}"
flock -n 9 || exit 0

if [[ ! -f "${ENV_FILE}" ]]; then
  exit 0
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

if [[ "${AUTO_HA_ENABLED:-0}" != "1" ]]; then
  exit 0
fi

if [[ -z "${CF_API_TOKEN:-}" || "${CF_API_TOKEN}" == REPLACE_* || "${CF_API_TOKEN}" == "PASTE_TOKEN_HERE" ]]; then
  exit 0
fi

PRIMARY_DOMAIN="${PRIMARY_DOMAIN:-vietqora.io.vn}"
APP_DIR="${VPS1_APP_DIR:-/opt/vietqora}"

# Tự động tra cứu CF_ZONE_ID nếu chưa lưu sẵn
if [[ -z "${CF_ZONE_ID:-}" || "${CF_ZONE_ID}" == REPLACE_* ]]; then
  CF_ZONE_ID="$(curl -fsS --max-time 8 -H "Authorization: Bearer ${CF_API_TOKEN}" \
    "https://api.cloudflare.com/client/v4/zones?name=${PRIMARY_DOMAIN}" \
    | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['id'] if r else '')" 2>/dev/null || true)"
fi
if [[ -z "${CF_ZONE_ID:-}" ]]; then
  exit 0
fi

CURRENT_TARGET="$(curl -fsS --max-time 8 -H "Authorization: Bearer ${CF_API_TOKEN}" \
  "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records?type=CNAME&name=${PRIMARY_DOMAIN}" \
  | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['content'] if r else '')" 2>/dev/null || true)"

if [[ -z "${CURRENT_TARGET}" ]]; then
  exit 0
fi

# Nếu DNS Cloudflare đang trỏ sang VPS 2 (Tunnel #2) -> VPS 1 không được phép chạy Active!
if [[ -n "${CF_TUNNEL_VPS2_TARGET:-}" && "${CURRENT_TARGET}" == "${CF_TUNNEL_VPS2_TARGET}" ]]; then
  RUNNING_APP="$(docker ps --format '{{.Names}}' 2>/dev/null | grep -E '^vietqora-(cloudflared|nginx|api|gotrue|web)$' || true)"
  if [[ -n "${RUNNING_APP}" ]]; then
    echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] SELF-FENCE: Cloudflare đang trỏ về VPS 2 (${CURRENT_TARGET}). Tự tắt stack Active trên VPS 1 để chống Split-Brain!"
    cd "${APP_DIR}"
    docker compose -f deploy/docker-compose.tunnel.yml \
      -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
      --env-file deploy/.env.prod stop cloudflared nginx vietqora-api gotrue web || true
  fi
fi
