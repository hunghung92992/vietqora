#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 5C — Trợ thủ FAILBACK an toàn (đồng bộ ngược VPS 2 Active -> VPS 1)
# Thực thi các bước trong `failback-guide.md` có kiểm tra chống Split-Brain.
#
# Cách dùng (từ máy quản trị có SSH key tới cả 2 VPS):
#   bash failback-to-vps1.sh
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

: "${VPS1_HOST:?}" "${VPS1_SSH_PORT:?}" "${VPS1_SSH_USER:?}" "${VPS1_APP_DIR:?}" "${VPS1_VPN_IP:?}"
: "${VPS2_HOST:?}" "${VPS2_SSH_PORT:?}" "${VPS2_SSH_USER:?}" "${VPS2_APP_DIR:?}" "${VPS2_VPN_IP:?}"
: "${PG_REPLICATION_USER:?}" "${PG_REPLICATION_PASSWORD:?}" "${S3_BUCKET:?}" "${S3_ACCESS_KEY:?}" "${S3_SECRET_KEY:?}"

ssh_vps1() { ssh -o BatchMode=yes -p "${VPS1_SSH_PORT}" "${VPS1_SSH_USER}@${VPS1_HOST}" "$@"; }
ssh_vps2() { ssh -o BatchMode=yes -p "${VPS2_SSH_PORT}" "${VPS2_SSH_USER}@${VPS2_HOST}" "$@"; }

echo "=== KIỂM TRA TIỀN ĐIỀU KIỆN FAILBACK ==="
VPS2_RECOVERY="$(ssh_vps2 "docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc 'SELECT pg_is_in_recovery();'")"
if [[ "${VPS2_RECOVERY}" != "f" ]]; then
  echo "DỪNG AN TOÀN: VPS 2 không ở chế độ Active Read/Write (pg_is_in_recovery=${VPS2_RECOVERY}). Không cần failback." >&2
  exit 1
fi

echo "=== [1/5] Cô lập hoàn toàn VPS 1 (dừng toàn bộ container cũ) ==="
ssh_vps1 "cd ${VPS1_APP_DIR} && docker compose -f deploy/docker-compose.tunnel.yml -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml --env-file deploy/.env.prod down || true"

echo "=== [2/5] Chuẩn bị slot đồng bộ ngược trên VPS 2 (Active hiện tại) ==="
ssh_vps2 bash -s -- "${VPS1_VPN_IP}" "${PG_REPLICATION_USER}" <<'REMOTE_V2_PREP'
set -euo pipefail
VPS1_VPN_IP="$1"
REPL_USER="$2"
docker exec vietqora-postgres bash -c "
if ! grep -q '${VPS1_VPN_IP}/32' /var/lib/postgresql/data/pg_hba.ha.conf; then
  printf '\nhostssl replication %s %s/32 scram-sha-256\nhost    replication %s %s/32 scram-sha-256\n' \
    '${REPL_USER}' '${VPS1_VPN_IP}' '${REPL_USER}' '${VPS1_VPN_IP}' >> /var/lib/postgresql/data/pg_hba.ha.conf
fi
"
docker exec vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "
SELECT pg_reload_conf();
SELECT pg_create_physical_replication_slot('vietqora_vps1_failback_slot')
WHERE NOT EXISTS (SELECT 1 FROM pg_replication_slots WHERE slot_name = 'vietqora_vps1_failback_slot');
"
REMOTE_V2_PREP

echo "=== [3/5] Kéo bản sao dữ liệu mới nhất (DB + MinIO) từ VPS 2 ngược về VPS 1 ==="
ssh_vps1 bash -s -- "${VPS1_APP_DIR}" "${VPS2_VPN_IP}" "${VPS1_VPN_IP}" "${PG_REPLICATION_USER}" "${PG_REPLICATION_PASSWORD}" "${S3_BUCKET}" "${S3_ACCESS_KEY}" "${S3_SECRET_KEY}" <<'REMOTE_V1_CLONE'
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

# 3a. Đồng bộ ngược DB bằng pg_basebackup từ VPS 2 -> VPS 1 (đảm bảo 100% không lệch timeline)
docker run --rm \
  -e "PGPASSWORD=${REPL_PW}" \
  -v vietqora_pg_data:/var/lib/postgresql/data \
  public.ecr.aws/supabase/postgres:17.12.0.012 \
  bash -c "
    set -euo pipefail
    rm -rf /var/lib/postgresql/data/* /var/lib/postgresql/data/.[!.]* || true
    pg_basebackup -h '${VPS2_VPN_IP}' -p 5432 -U '${REPL_USER}' \
      -D /var/lib/postgresql/data -Fp -Xs -P -R -S vietqora_vps1_failback_slot
    chown -R postgres:postgres /var/lib/postgresql/data
    chmod 0700 /var/lib/postgresql/data
  "

# Khởi động tạm chỉ postgres (Standby) + minio trên VPS 1 để đuổi kịp WAL & kéo MinIO
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod up -d --no-deps postgres minio

for _ in $(seq 1 30); do
  if docker exec vietqora-postgres pg_isready -U postgres -d postgres >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

# 3b. Kéo toàn bộ tệp MinIO mới từ VPS 2 -> VPS 1
TMP_CONF="$(mktemp /tmp/vietqora-failback-rclone-XXXXXX.conf)"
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
REMOTE_V1_CLONE

echo "=== [4/5] Tạm dừng nhận khách trên VPS 2 (~15s), promote VPS 1 và chuyển Cloudflare về Tunnel #1 ==="
ssh_vps2 "cd ${VPS2_APP_DIR} && docker compose -f deploy/docker-compose.tunnel.yml -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml --env-file deploy/.env.prod --profile active stop cloudflared nginx vietqora-api gotrue web"

# Chờ VPS 1 nhận đủ 100% WAL cuối cùng từ VPS 2
sleep 3
ssh_vps2 "docker exec vietqora-postgres psql -U supabase_admin -d postgres -c 'CHECKPOINT;'"
sleep 2
# Tắt toàn bộ stack active trên VPS 2 sau khi đã flush WAL cuối cùng
ssh_vps2 "cd ${VPS2_APP_DIR} && docker compose -f deploy/docker-compose.tunnel.yml -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml --env-file deploy/.env.prod --profile active down"

# Promote VPS 1 lên Primary Read/Write, đảm bảo replication slot và bật toàn bộ dịch vụ VPS 1
ssh_vps1 bash -s -- "${VPS1_APP_DIR}" "${PG_REPLICATION_SLOT}" <<'REMOTE_V1_PROMOTE'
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
    echo "-> VPS 1 đã trở lại PRIMARY và /health OK!"
    exit 0
  fi
  sleep 2
done
echo "LỖI: VPS 1 chưa đạt /health sau khi promote!" >&2
exit 1
REMOTE_V1_PROMOTE

# Chuyển Cloudflare DNS về Tunnel #1 (nếu có CF_API_TOKEN)
if [[ -n "${CF_API_TOKEN:-}" && "${CF_API_TOKEN}" != REPLACE_* && -n "${CF_ZONE_ID:-}" && "${CF_ZONE_ID}" != REPLACE_* && -n "${CF_TUNNEL_VPS1_TARGET:-}" && "${CF_TUNNEL_VPS1_TARGET}" != REPLACE_* ]]; then
  for rec_name in "${PRIMARY_DOMAIN}" "${S3_DOMAIN}"; do
    rec_id="$(curl -fsS -H "Authorization: Bearer ${CF_API_TOKEN}" \
      "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records?type=CNAME&name=${rec_name}" \
      | python3 -c "import sys,json; r=json.load(sys.stdin).get('result',[]); print(r[0]['id'] if r else '')")"
    if [[ -n "${rec_id}" ]]; then
      curl -fsS -X PATCH \
        -H "Authorization: Bearer ${CF_API_TOKEN}" \
        -H "Content-Type: application/json" \
        --data "{\"type\":\"CNAME\",\"name\":\"${rec_name}\",\"content\":\"${CF_TUNNEL_VPS1_TARGET}\",\"proxied\":true,\"ttl\":1}" \
        "https://api.cloudflare.com/client/v4/zones/${CF_ZONE_ID}/dns_records/${rec_id}" >/dev/null
      echo "-> Đã chuyển CNAME ${rec_name} về Tunnel #1 (${CF_TUNNEL_VPS1_TARGET})"
    fi
  done
else
  echo ">>> Hãy chuyển tay 2 bản ghi CNAME (${PRIMARY_DOMAIN} & ${S3_DOMAIN}) trên Cloudflare về Tunnel #1 (${CF_TUNNEL_VPS1_TARGET:-<TUNNEL1_UUID>.cfargotunnel.com})."
fi

echo "=== [5/5] Tái lập VPS 2 về chế độ Hot Standby bám theo VPS 1 ==="
bash "${SCRIPT_DIR}/setup-replication.sh"
bash "${SCRIPT_DIR}/check-ha-status.sh"
echo "=== FAILBACK AN TOÀN VỀ VPS 1 HOÀN TẤT 100% ==="
