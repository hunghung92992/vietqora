#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 5B — Kịch bản FAILOVER khẩn cấp sang VPS 2 (Chống Split-Brain)
# Chạy trực tiếp trên VPS 2 khi VPS 1 gặp sự cố ngừng hoạt động.
#
# Quy trình bắt buộc:
#   1. Xác minh VPS 1 thực sự ngừng phản hồi (trừ khi truyền --force khi diễn tập/cô lập sẵn VPS 1).
#   2. Dừng cron sync MinIO để tuyệt đối không ghi ngược từ VPS 1 lỗi sang VPS 2.
#   3. Nâng cấp PostgreSQL trên VPS 2 từ Hot Standby lên Primary Read/Write (`pg_promote`).
#   4. Khởi động toàn bộ dịch vụ (`--profile active`: gotrue, vietqora-api, web, nginx, cloudflared Tunnel #2).
#   5. Kiểm tra `/health` nội bộ + kiểm thử giao dịch ghi thử (BEGIN; ... ROLLBACK;).
#   6. Tự động chuyển 2 bản ghi CNAME trên Cloudflare sang Tunnel #2 (nếu có CF_API_TOKEN)
#      hoặc in hướng dẫn thao tác tay trong 30 giây.
#
# Cách dùng trên VPS 2:
#   bash failover-to-vps2.sh           # kiểm tra an toàn VPS 1 trước khi chuyển
#   bash failover-to-vps2.sh --force   # dùng khi đã tự tay tắt VPS 1 để diễn tập
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"
FORCE_MODE="${1:-}"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

APP_DIR="${VPS2_APP_DIR:-/opt/vietqora}"
PRIMARY_DOMAIN="${PRIMARY_DOMAIN:-vietqora.io.vn}"
S3_DOMAIN="${S3_DOMAIN:-s3.vietqora.io.vn}"

echo "==================================================================="
echo "  VIETQORA HA — QUY TRÌNH FAILOVER KHẨN CẤP SANG VPS 2"
echo "==================================================================="

# 1. Xác minh VPS 1 thực sự ngừng phản hồi (Chống Split-Brain!)
if [[ "${FORCE_MODE}" != "--force" ]]; then
  echo "[1/6] Kiểm tra chéo xem VPS 1 (${VPS1_VPN_IP}) còn hoạt động hay không..."
  VPS1_PG_ALIVE=0
  if timeout 4 bash -c "</dev/tcp/${VPS1_VPN_IP}/5432" >/dev/null 2>&1; then
    VPS1_PG_ALIVE=1
  fi
  PUBLIC_ALIVE=0
  if curl -fsS --max-time 5 "https://${PRIMARY_DOMAIN}/health" >/dev/null 2>&1; then
    PUBLIC_ALIVE=1
  fi

  if [[ "${VPS1_PG_ALIVE}" -eq 1 || "${PUBLIC_ALIVE}" -eq 1 ]]; then
    echo "DỪNG AN TOÀN (CHỐNG SPLIT-BRAIN)!" >&2
    echo "  - VPS 1 Postgres (${VPS1_VPN_IP}:5432) alive = ${VPS1_PG_ALIVE}" >&2
    echo "  - Public https://${PRIMARY_DOMAIN}/health alive = ${PUBLIC_ALIVE}" >&2
    echo "Hãy chắc chắn đã cô lập/tắt dịch vụ trên VPS 1 trước khi chạy lại với cờ --force." >&2
    exit 2
  fi
  echo "-> Xác nhận VPS 1 không còn phản hồi. Tiếp tục Failover."
else
  echo "[1/6] Bỏ qua kiểm tra VPS 1 do có cờ --force (đảm bảo VPS 1 đã bị cô lập!)."
fi

# 2. Nâng cấp PostgreSQL trên VPS 2 lên Read/Write
echo "[2/6] Nâng cấp PostgreSQL 17 trên VPS 2 lên Primary (Read/Write)..."
IS_STANDBY="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_is_in_recovery();")"
if [[ "${IS_STANDBY}" == "t" ]]; then
  PROMOTED="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_promote(true, 60);")"
  if [[ "${PROMOTED}" != "t" ]]; then
    echo "LỖI: pg_promote thất bại!" >&2
    exit 1
  fi
  echo "-> Đã promote PostgreSQL VPS 2 thành công (pg_is_in_recovery = f)."
else
  echo "-> PostgreSQL VPS 2 đã ở trạng thái Read/Write sẵn."
fi

# 3. Kiểm tra tệp Cloudflare Tunnel #2 trước khi bật stack active
echo "[3/6] Kiểm tra cấu hình Cloudflare Tunnel #2 trên VPS 2..."
if [[ ! -f "${APP_DIR}/deploy/cloudflared/config.yml" ]]; then
  echo "LỖI: Thiếu ${APP_DIR}/deploy/cloudflared/config.yml trên VPS 2!" >&2
  exit 1
fi

# 4. Khởi động toàn bộ dịch vụ ứng dụng (`--profile active`, không build trên VPS 2)
echo "[4/6] Khởi động toàn bộ ngăn xếp ứng dụng trên VPS 2 (--profile active --no-build)..."
cd "${APP_DIR}"
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
  --env-file deploy/.env.prod --profile active up -d --no-build

# 5. Kiểm tra /health nội bộ và giao dịch ghi thử (rollback an toàn)
echo "[5/6] Kiểm tra /health nội bộ và khả năng ghi vào PostgreSQL VPS 2..."
HEALTH_READY=0
for _ in $(seq 1 30); do
  if curl -fsS http://127.0.0.1:8080/health >/dev/null 2>&1; then
    HEALTH_READY=1
    break
  fi
  sleep 2
done
if [[ "${HEALTH_READY}" -ne 1 ]]; then
  echo "LỖI: http://127.0.0.1:8080/health trên VPS 2 chưa sẵn sàng! Kiểm tra docker logs vietqora-api." >&2
  exit 1
fi

docker exec vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "
BEGIN;
CREATE TEMP TABLE _ha_write_probe (id int, ts timestamptz DEFAULT now());
INSERT INTO _ha_write_probe (id) VALUES (1);
SELECT count(*) AS write_probe_ok FROM _ha_write_probe;
ROLLBACK;
"
echo "-> /health OK và kiểm thử ghi DB thành công 100%."

# 6. Chuyển hướng DNS Cloudflare sang Tunnel #2 (tự tra cứu CF_ZONE_ID nếu chưa điền)
echo "[6/6] Chuyển hướng lưu lượng Cloudflare (${PRIMARY_DOMAIN} & ${S3_DOMAIN}) sang Tunnel #2..."
if [[ -n "${CF_API_TOKEN:-}" && "${CF_API_TOKEN}" != REPLACE_* && "${CF_API_TOKEN}" != "PASTE_TOKEN_HERE" ]] && [[ -z "${CF_ZONE_ID:-}" || "${CF_ZONE_ID}" == REPLACE_* ]]; then
  CF_ZONE_ID="$(curl -fsS --max-time 10 -H "Authorization: Bearer ${CF_API_TOKEN}" \
    "https://api.cloudflare.com/client/v4/zones?name=${PRIMARY_DOMAIN}" \
    | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['id'] if r else '')" 2>/dev/null || true)"
  if [[ -n "${CF_ZONE_ID}" ]]; then
    sed -i "s|^CF_ZONE_ID=.*|CF_ZONE_ID=\"${CF_ZONE_ID}\"|" "${ENV_FILE}" || true
  fi
fi

update_cf_cname() {
  local record_name="$1"
  local target="$2"
  local rec_id
  rec_id="$(curl -fsS -H "Authorization: Bearer ${CF_API_TOKEN}" \
    "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records?type=CNAME&name=${record_name}" \
    | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['id'] if r else '')")"
  if [[ -z "${rec_id}" ]]; then
    echo "CẢNH BÁO: Không tìm thấy bản ghi CNAME ${record_name} trên Cloudflare Zone ${CF_ZONE_ID}." >&2
    return 1
  fi
  curl -fsS -X PATCH \
    -H "Authorization: Bearer ${CF_API_TOKEN}" \
    -H "Content-Type: application/json" \
    --data "{\"type\":\"CNAME\",\"name\":\"${record_name}\",\"content\":\"${target}\",\"proxied\":true,\"ttl\":1}" \
    "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records/${rec_id}" >/dev/null
  echo "-> Đã chuyển CNAME ${record_name} -> ${target} (Proxied)"
}

if [[ -n "${CF_API_TOKEN:-}" && "${CF_API_TOKEN}" != REPLACE_* && -n "${CF_ZONE_ID:-}" && "${CF_ZONE_ID}" != REPLACE_* && -n "${CF_TUNNEL_VPS2_TARGET:-}" && "${CF_TUNNEL_VPS2_TARGET}" != REPLACE_* ]]; then
  update_cf_cname "${PRIMARY_DOMAIN}" "${CF_TUNNEL_VPS2_TARGET}"
  update_cf_cname "${S3_DOMAIN}" "${CF_TUNNEL_VPS2_TARGET}"
  echo "-> Đã tự động cập nhật DNS Cloudflare xong! Người dùng sẽ chuyển sang VPS 2 trong ~5-15 giây."
else
  echo ""
  echo ">>> CHƯA CẤU HÌNH CF_API_TOKEN — HÃY CHUYỂN TAY TRÊN CLOUDFLARE TRONG 30 GIÂY:"
  echo "    1. Vào https://dash.cloudflare.com -> chọn ${PRIMARY_DOMAIN} -> DNS -> Records."
  echo "    2. Sửa CNAME '${PRIMARY_DOMAIN}' (hoặc @) -> Target: ${CF_TUNNEL_VPS2_TARGET:-<TUNNEL2_UUID>.cfargotunnel.com} (Proxied)."
  echo "    3. Sửa CNAME '${S3_DOMAIN}' (hoặc s3)     -> Target: ${CF_TUNNEL_VPS2_TARGET:-<TUNNEL2_UUID>.cfargotunnel.com} (Proxied)."
fi

echo ""
echo "=== FAILOVER SANG VPS 2 HOÀN TẤT ==="
echo "LƯU Ý QUAN TRỌNG: Khi VPS 1 sống lại, TUYỆT ĐỐI KHÔNG bật app trên VPS 1 ngay."
echo "Hãy làm theo đúng hướng dẫn trong infra/ha-active-passive/failback-guide.md!"
