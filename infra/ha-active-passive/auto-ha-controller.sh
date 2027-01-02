#!/usr/bin/env bash
# =============================================================================
# BỘ ĐIỀU KHIỂN TỰ ĐỘNG 2 CHIỀU ACTIVE-PASSIVE HA (chạy mỗi 1 phút trên VPS 2)
#   1. Auto-Failover (VPS 1 -> VPS 2):
#      Chỉ kích hoạt khi ĐỒNG THỜI CẢ 2 KÊNH (Public HTTPS /health VÀ nội bộ Tailscale
#      Postgres 5432 + wal_receiver) cùng chết liên tiếp đủ AUTO_FAILOVER_STRIKES lần (~90s).
#   2. Auto-Failback không mất dữ liệu (VPS 2 -> VPS 1):
#      Chỉ kích hoạt khi VPS 2 đang Active VÀ VPS 1 đã sống lại ổn định liên tục tối thiểu
#      AUTO_FAILBACK_STABLE_SECONDS (mặc định 600s = 10 phút) qua Tailscale SSH.
#      Tự động kéo ngược 100% DB + MinIO mới nhất về VPS 1, chuyển DNS Cloudflare về Tunnel #1
#      và đưa VPS 2 về lại Hot Standby.
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"
LOCK_FILE="/var/lock/vietqora-auto-ha.lock"
STRIKE_FILE="/var/run/vietqora-failover.strikes"
STABLE_SINCE_FILE="/var/run/vietqora-failback.since"
HA_SSH_KEY="/root/.ssh/id_vietqora_ha_ed25519"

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
  echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] AUTO-HA CHỜ: Chưa nạp CF_API_TOKEN vào ${ENV_FILE}."
  exit 0
fi

PRIMARY_DOMAIN="${PRIMARY_DOMAIN:-vietqora.io.vn}"
S3_DOMAIN="${S3_DOMAIN:-s3.vietqora.io.vn}"
AUTO_FAILOVER_STRIKES="${AUTO_FAILOVER_STRIKES:-2}"
AUTO_FAILBACK_ENABLED="${AUTO_FAILBACK_ENABLED:-1}"
AUTO_FAILBACK_STABLE_SECONDS="${AUTO_FAILBACK_STABLE_SECONDS:-600}"
AUTO_FAILBACK_WINDOW="${AUTO_FAILBACK_WINDOW:-}"

log() { echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] [auto-ha] $*"; }

notify() {
  local msg="$1"
  log "NOTIFY: ${msg}"
  if [[ -n "${TELEGRAM_BOT_TOKEN:-}" && -n "${TELEGRAM_CHAT_ID:-}" ]]; then
    curl -fsS --max-time 10 \
      -X POST "https://api.telegram.org/bot${TELEGRAM_BOT_TOKEN}/sendMessage" \
      -d "chat_id=${TELEGRAM_CHAT_ID}" \
      --data-urlencode "text=[VIETQORA AUTO-HA] ${msg}" >/dev/null || true
  fi
}

ensure_cf_zone_id() {
  if [[ -z "${CF_ZONE_ID:-}" || "${CF_ZONE_ID}" == REPLACE_* ]]; then
    CF_ZONE_ID="$(curl -fsS --max-time 10 -H "Authorization: Bearer ${CF_API_TOKEN}" \
      "https://api.cloudflare.com/client/v4/zones?name=${PRIMARY_DOMAIN}" \
      | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['id'] if r else '')" 2>/dev/null || true)"
    if [[ -n "${CF_ZONE_ID}" ]]; then
      sed -i "s|^CF_ZONE_ID=.*|CF_ZONE_ID=\"${CF_ZONE_ID}\"|" "${ENV_FILE}"
      export CF_ZONE_ID
    fi
  fi
  [[ -n "${CF_ZONE_ID:-}" ]]
}

update_cf_cname() {
  local record_name="$1"
  local target="$2"
  local rec_id
  rec_id="$(curl -fsS --max-time 10 -H "Authorization: Bearer ${CF_API_TOKEN}" \
    "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records?type=CNAME&name=${record_name}" \
    | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['id'] if r else '')")"
  if [[ -z "${rec_id}" ]]; then
    log "LỖI: Không tìm thấy CNAME ${record_name} trên Cloudflare."
    return 1
  fi
  curl -fsS --max-time 10 -X PATCH \
    -H "Authorization: Bearer ${CF_API_TOKEN}" \
    -H "Content-Type: application/json" \
    --data "{\"type\":\"CNAME\",\"name\":\"${record_name}\",\"content\":\"${target}\",\"proxied\":true,\"ttl\":1}" \
    "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records/${rec_id}" >/dev/null
  log "Đã cập nhật CNAME ${record_name} -> ${target}"
}

ssh_vps1_vpn() {
  ssh -i "${HA_SSH_KEY}" -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=6 "root@${VPS1_VPN_IP}" "$@"
}

if ! ensure_cf_zone_id; then
  log "LỖI: Không xác thực được CF_API_TOKEN / không lấy được CF_ZONE_ID cho ${PRIMARY_DOMAIN}."
  exit 1
fi

IS_STANDBY="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_is_in_recovery();" 2>/dev/null || echo "err")"

# =============================================================================
# NHÁNH 1: VPS 2 ĐANG LÀ HOT STANDBY -> GIÁM SÁT & TỰ ĐỘNG FAILOVER KHI VPS 1 SẬP
# =============================================================================
if [[ "${IS_STANDBY}" == "t" ]]; then
  rm -f "${STABLE_SINCE_FILE}"

  check_dual_path() {
    local pub_ok=0 vpn_ok=0 wal_ok=0
    if curl -fsS --max-time 6 "https://${PRIMARY_DOMAIN}/health" >/dev/null 2>&1; then
      pub_ok=1
    fi
    if timeout 4 bash -c "</dev/tcp/${VPS1_VPN_IP}/5432" >/dev/null 2>&1; then
      vpn_ok=1
    fi
    local wal_st
    wal_st="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT status FROM pg_stat_wal_receiver LIMIT 1;" 2>/dev/null || echo "")"
    if [[ "${wal_st}" == "streaming" ]]; then
      wal_ok=1
    fi
    echo "${pub_ok} ${vpn_ok} ${wal_ok}"
  }

  read -r PUB_OK VPN_OK WAL_OK <<<"$(check_dual_path)"

  if [[ "${PUB_OK}" -eq 1 ]]; then
    # Kênh công khai vẫn 200 OK -> TUYỆT ĐỐI không failover (kể cả khi VPN tạm đứt)
    echo "0" > "${STRIKE_FILE}"
    exit 0
  fi

  if [[ "${VPN_OK}" -eq 1 || "${WAL_OK}" -eq 1 ]]; then
    # Web công khai lỗi nhưng DB VPS 1 vẫn sống qua VPN -> chỉ cảnh báo, chưa tự promote
    log "CẢNH BÁO: HTTPS /health lỗi nhưng DB VPS 1 vẫn sống (vpn=${VPN_OK}, wal=${WAL_OK}) -> không tự failover để tránh Split-Brain."
    exit 0
  fi

  # Cả 2 kênh đều chết -> tăng bộ đếm strike
  PREV="$(cat "${STRIKE_FILE}" 2>/dev/null || echo "0")"
  STRIKES=$((PREV + 1))
  echo "${STRIKES}" > "${STRIKE_FILE}"
  log "Phát hiện cả 2 kênh tới VPS 1 đều mất kết nối (strike ${STRIKES}/${AUTO_FAILOVER_STRIKES})."

  if [[ "${STRIKES}" -lt "${AUTO_FAILOVER_STRIKES}" ]]; then
    exit 0
  fi

  # Xác minh kép thêm 20 giây lần cuối trước khi bấm nút Failover thật
  sleep 20
  read -r PUB_OK2 VPN_OK2 WAL_OK2 <<<"$(check_dual_path)"
  if [[ "${PUB_OK2}" -eq 1 || "${VPN_OK2}" -eq 1 || "${WAL_OK2}" -eq 1 ]]; then
    log "VPS 1 đã phản hồi trở lại trong lượt xác minh cuối -> hủy failover."
    echo "0" > "${STRIKE_FILE}"
    exit 0
  fi

  notify "Xác nhận VPS 1 ngừng hoạt động cả 2 kênh (~90s). Bắt đầu TỰ ĐỘNG FAILOVER sang VPS 2!"
  bash "${SCRIPT_DIR}/failover-to-vps2.sh"
  echo "0" > "${STRIKE_FILE}"
  notify "TỰ ĐỘNG FAILOVER SANG VPS 2 HOÀN TẤT! ${PRIMARY_DOMAIN} đã chuyển sang Tunnel #2."
  exit 0
fi

# =============================================================================
# NHÁNH 2: VPS 2 ĐANG LÀ ACTIVE PRIMARY -> TỰ ĐỘNG FAILBACK KHI VPS 1 ỔN ĐỊNH LẠI
# =============================================================================
if [[ "${IS_STANDBY}" == "f" ]]; then
  if [[ "${AUTO_FAILBACK_ENABLED}" != "1" ]]; then
    exit 0
  fi

  if [[ ! -f "${HA_SSH_KEY}" ]]; then
    log "CẢNH BÁO: Thiếu khóa SSH nội bộ ${HA_SSH_KEY} để tự động Failback sang VPS 1."
    exit 0
  fi

  # Kiểm tra khung giờ cho phép Failback (nếu cài Cách 2: VD "01-04"; Cách 1 để trống = 24/7)
  if [[ -n "${AUTO_FAILBACK_WINDOW}" ]]; then
    CUR_HOUR="$(TZ=Asia/Ho_Chi_Minh date +%H)"
    WIN_START="${AUTO_FAILBACK_WINDOW%-*}"
    WIN_END="${AUTO_FAILBACK_WINDOW#*-}"
    if (( 10#${CUR_HOUR} < 10#${WIN_START} || 10#${CUR_HOUR} >= 10#${WIN_END} )); then
      exit 0
    fi
  fi

  # Kiểm tra VPS 1 đã sống lại & Docker sẵn sàng qua Tailscale SSH chưa
  if ! ssh_vps1_vpn "docker info >/dev/null 2>&1 && echo VPS1_UP_OK" >/dev/null 2>&1; then
    rm -f "${STABLE_SINCE_FILE}"
    exit 0
  fi

  NOW_EPOCH="$(date -u +%s)"
  if [[ ! -f "${STABLE_SINCE_FILE}" ]]; then
    echo "${NOW_EPOCH}" > "${STABLE_SINCE_FILE}"
    log "VPS 1 đã sống lại qua Tailscale! Bắt đầu đếm thời gian ổn định liên tục (${AUTO_FAILBACK_STABLE_SECONDS}s) trước khi tự Failback."
    exit 0
  fi

  SINCE_EPOCH="$(cat "${STABLE_SINCE_FILE}")"
  STABLE_SEC=$((NOW_EPOCH - SINCE_EPOCH))
  if [[ "${STABLE_SEC}" -lt "${AUTO_FAILBACK_STABLE_SECONDS}" ]]; then
    log "VPS 1 đã ổn định ${STABLE_SEC}s / ${AUTO_FAILBACK_STABLE_SECONDS}s — tiếp tục theo dõi."
    exit 0
  fi

  notify "VPS 1 đã ổn định liên tục ${STABLE_SEC}s. Bắt đầu TỰ ĐỘNG FAILBACK không mất dữ liệu từ VPS 2 -> VPS 1!"

  # Bước 1: Cô lập hoàn toàn VPS 1
  ssh_vps1_vpn "cd ${VPS1_APP_DIR} && docker compose -f deploy/docker-compose.tunnel.yml -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml --env-file deploy/.env.prod down || true"

  # Bước 2: Mở quyền & slot đồng bộ ngược trên VPS 2 (trong khi VPS 2 VẪN đang phục vụ khách bình thường)
  docker exec vietqora-postgres bash -c "
  if ! grep -q '${VPS1_VPN_IP}/32' /var/lib/postgresql/data/pg_hba.ha.conf; then
    printf '\nhostssl replication %s %s/32 scram-sha-256\nhost    replication %s %s/32 scram-sha-256\n' \
      '${PG_REPLICATION_USER}' '${VPS1_VPN_IP}' '${PG_REPLICATION_USER}' '${VPS1_VPN_IP}' >> /var/lib/postgresql/data/pg_hba.ha.conf
  fi
  "
  docker exec vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "SELECT pg_reload_conf();"
  docker exec vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "
  SELECT pg_create_physical_replication_slot('vietqora_vps1_failback_slot')
  WHERE NOT EXISTS (SELECT 1 FROM pg_replication_slots WHERE slot_name = 'vietqora_vps1_failback_slot');
  "

  # Bước 3: Kéo toàn bộ DB + MinIO mới nhất từ VPS 2 -> VPS 1 (nếu lỗi ở đây, VPS 2 vẫn tiếp tục chạy bình thường!)
  if ! ssh_vps1_vpn bash -s -- "${VPS1_APP_DIR}" "${VPS2_VPN_IP}" "${VPS1_VPN_IP}" "${PG_REPLICATION_USER}" "${PG_REPLICATION_PASSWORD}" "${S3_BUCKET}" "${S3_ACCESS_KEY}" "${S3_SECRET_KEY}" <<'REMOTE_SYNC_V1'
set -euo pipefail
APP_DIR="$1"
VPS2_VPN_IP="$2"
VPS1_VPN_IP="$3"
REPL_USER="$4"
REPL_PW="$5"
S3_BUCKET="$6"
S3_ACCESS_KEY="$7"
S3_SECRET_KEY="$8"

cd "${APP_DIR}"
docker run --rm \
  -e "PGPASSWORD=${REPL_PW}" \
  -v vietqora_pg_data:/var/lib/postgresql/data \
  public.ecr.aws/supabase/postgres:17.12.0.012 \
  bash -c "
    set -euo pipefail
    rm -rf /var/lib/postgresql/data/* /var/lib/postgresql/data/.[!.]* || true
    pg_basebackup -h '${VPS2_VPN_IP}' -p 5432 -U '${REPL_USER}' \
      -D /var/lib/postgresql/data -Fp -Xs -P -R -S vietqora_vps1_failback_slot
    printf '\nhot_standby = on\nwal_log_hints = on\nwal_keep_size = 512MB\nmax_slot_wal_keep_size = 2GB\n' >> /var/lib/postgresql/data/postgresql.auto.conf
    chown -R postgres:postgres /var/lib/postgresql/data
    chmod 0700 /var/lib/postgresql/data
  "

docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod up -d --no-deps --no-build postgres minio

for _ in $(seq 1 30); do
  if docker exec vietqora-postgres pg_isready -U postgres -d postgres >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

TMP_CONF="$(mktemp /tmp/vq-autofb-rclone-XXXXXX.conf)"
trap 'rm -f "${TMP_CONF}"' EXIT
chmod 600 "${TMP_CONF}"
cat > "${TMP_CONF}" <<EOF
[vps2_minio]
type = s3
provider = Minio
env_auth = false
access_key_id = ${S3_ACCESS_KEY}
secret_access_key = ${S3_SECRET_KEY}
endpoint = http://${VPS2_VPN_IP}:9000
region = us-east-1

[vps1_minio]
type = s3
provider = Minio
env_auth = false
access_key_id = ${S3_ACCESS_KEY}
secret_access_key = ${S3_SECRET_KEY}
endpoint = http://${VPS1_VPN_IP}:9000
region = us-east-1
EOF
rclone --config "${TMP_CONF}" sync "vps2_minio:${S3_BUCKET}" "vps1_minio:${S3_BUCKET}" --transfers 4 --fast-list
REMOTE_SYNC_V1
  then
    rm -f "${STABLE_SINCE_FILE}"
    notify "Đồng bộ ngược sang VPS 1 gặp lỗi tạm thời — giữ nguyên VPS 2 tiếp tục phục vụ khách an toàn!"
    exit 1
  fi

  # Bước 4: Đóng nhận tải trên VPS 2 (~15s), flush WAL cuối cùng, promote VPS 1 và chuyển DNS về Tunnel #1
  cd "${VPS2_APP_DIR}"
  docker compose -f deploy/docker-compose.tunnel.yml \
    -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
    --env-file deploy/.env.prod --profile active stop cloudflared nginx vietqora-api gotrue web
  docker exec vietqora-postgres psql -U supabase_admin -d postgres -c "CHECKPOINT;"
  sleep 3
  docker compose -f deploy/docker-compose.tunnel.yml \
    -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
    --env-file deploy/.env.prod --profile active down

  ssh_vps1_vpn bash -s -- "${VPS1_APP_DIR}" "${PG_REPLICATION_SLOT}" <<'REMOTE_PROMOTE_V1'
set -euo pipefail
cd "$1"
REPL_SLOT="$2"
docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_promote(true, 60);"
docker exec vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "
SELECT pg_create_physical_replication_slot('${REPL_SLOT}')
WHERE NOT EXISTS (SELECT 1 FROM pg_replication_slots WHERE slot_name = '${REPL_SLOT}');
"
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod up -d --no-build
for _ in $(seq 1 30); do
  if curl -fsS http://127.0.0.1:8080/health >/dev/null 2>&1; then
    exit 0
  fi
  sleep 2
done
exit 1
REMOTE_PROMOTE_V1

  update_cf_cname "${PRIMARY_DOMAIN}" "${CF_TUNNEL_VPS1_TARGET}"
  update_cf_cname "${S3_DOMAIN}" "${CF_TUNNEL_VPS1_TARGET}"

  # Bước 5: Đưa VPS 2 trở lại Hot Standby bám theo VPS 1
  docker run --rm \
    -e "PGPASSWORD=${PG_REPLICATION_PASSWORD}" \
    -v vietqora_pg_data:/var/lib/postgresql/data \
    public.ecr.aws/supabase/postgres:17.12.0.012 \
    bash -c "
      set -euo pipefail
      rm -rf /var/lib/postgresql/data/* /var/lib/postgresql/data/.[!.]* || true
      pg_basebackup -h '${VPS1_VPN_IP}' -p 5432 -U '${PG_REPLICATION_USER}' \
        -D /var/lib/postgresql/data -Fp -Xs -P -R -S '${PG_REPLICATION_SLOT}'
      printf '\nhot_standby = on\nhot_standby_feedback = on\nwal_log_hints = on\nmax_slot_wal_keep_size = 512MB\n' >> /var/lib/postgresql/data/postgresql.auto.conf
      chown -R postgres:postgres /var/lib/postgresql/data
      chmod 0700 /var/lib/postgresql/data
    "

  docker compose -f deploy/docker-compose.tunnel.yml \
    -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
    --env-file deploy/.env.prod up -d --no-build postgres minio

  rm -f "${STABLE_SINCE_FILE}"
  echo "0" > "${STRIKE_FILE}"
  notify "TỰ ĐỘNG FAILBACK VỀ VPS 1 HOÀN TẤT 100%! ${PRIMARY_DOMAIN} đã trở về VPS 1 (Primary) và VPS 2 đã quay lại Hot Standby."
fi
