#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 2 — Cấu hình PostgreSQL 17 Streaming Replication (VPS 1 -> VPS 2)
# Nguyên tắc an toàn:
#   1. Tự động chạy backup mã hóa đầy đủ trên VPS 1 TRƯỚC khi chỉnh bất kỳ tham số nào.
#   2. Dùng user `replicator` chỉ có quyền LOGIN + REPLICATION (không phải superuser).
#   3. Bật `wal_log_hints = on` để hỗ trợ `pg_rewind` khi Failback sau sự cố.
#   4. Cổng 5432 trên VPS 1 CHỈ gắn vào IP VPN (${VPS1_VPN_IP}:5432), KHÔNG BAO GIỜ mở 0.0.0.0.
#   5. VPS 2 khởi tạo bằng `pg_basebackup -R` và chạy ở chế độ Hot Standby (chỉ đọc).
#
# Cách chạy từ máy quản trị (hoặc VPS có SSH key tới cả 2 máy):
#   bash setup-replication.sh
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}. Hãy sao chép từ .env.example và điền đủ thông số." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

: "${VPS1_HOST:?}" "${VPS1_SSH_PORT:?}" "${VPS1_SSH_USER:?}" "${VPS1_APP_DIR:?}" "${VPS1_VPN_IP:?}"
: "${VPS2_HOST:?}" "${VPS2_SSH_PORT:?}" "${VPS2_SSH_USER:?}" "${VPS2_APP_DIR:?}" "${VPS2_VPN_IP:?}"
: "${PG_REPLICATION_USER:?}" "${PG_REPLICATION_PASSWORD:?}" "${PG_REPLICATION_SLOT:?}"

ssh_vps1() { ssh -o BatchMode=yes -p "${VPS1_SSH_PORT}" "${VPS1_SSH_USER}@${VPS1_HOST}" "$@"; }
ssh_vps2() { ssh -o BatchMode=yes -p "${VPS2_SSH_PORT}" "${VPS2_SSH_USER}@${VPS2_HOST}" "$@"; }

echo "=== [1/5] Sao lưu an toàn bắt buộc trên VPS 1 trước khi chỉnh PostgreSQL ==="
ssh_vps1 "cd ${VPS1_APP_DIR} && bash deploy/scripts/backup_vps_local.sh"

echo "=== [2/5] Tạo user replication + Replication Slot + bật cấu hình HA trên VPS 1 ==="
# Thoát dấu nháy đơn an toàn cho SQL literal
ESCAPED_PW="${PG_REPLICATION_PASSWORD//\'/\'\'}"
ssh_vps1 bash -s -- "${VPS1_APP_DIR}" "${VPS1_VPN_IP}" "${VPS2_VPN_IP}" "${PG_REPLICATION_USER}" "${ESCAPED_PW}" "${PG_REPLICATION_SLOT}" <<'REMOTE_VPS1'
set -euo pipefail
APP_DIR="$1"
VPS1_VPN_IP="$2"
VPS2_VPN_IP="$3"
REPL_USER="$4"
REPL_PW="$5"
REPL_SLOT="$6"

cd "${APP_DIR}"

# Ghi VPS1_VPN_IP vào deploy/.env.prod (idempotent)
if grep -q '^VPS1_VPN_IP=' deploy/.env.prod; then
  sed -i "s|^VPS1_VPN_IP=.*|VPS1_VPN_IP=${VPS1_VPN_IP}|" deploy/.env.prod
else
  printf '\nVPS1_VPN_IP=%s\n' "${VPS1_VPN_IP}" >> deploy/.env.prod
fi

# 1. Tạo hoặc cập nhật mật khẩu user replication (CHỈ quyền REPLICATION, không superuser)
docker exec -i vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 <<SQL
DO \$\$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '${REPL_USER}') THEN
    EXECUTE format('CREATE ROLE %I WITH REPLICATION LOGIN PASSWORD %L', '${REPL_USER}', '${REPL_PW}');
  ELSE
    EXECUTE format('ALTER ROLE %I WITH REPLICATION LOGIN PASSWORD %L', '${REPL_USER}', '${REPL_PW}');
  END IF;
END
\$\$;
SQL

# 2. Tạo bản pg_hba.ha.conf nằm trong volume bền vững /var/lib/postgresql/data
docker exec vietqora-postgres bash -c "
set -euo pipefail
cp /etc/postgresql/pg_hba.conf /var/lib/postgresql/data/pg_hba.ha.conf
if ! grep -q '# VIETQORA_HA_REPLICATION' /var/lib/postgresql/data/pg_hba.ha.conf; then
  cat >> /var/lib/postgresql/data/pg_hba.ha.conf <<EOF

# VIETQORA_HA_REPLICATION
hostssl replication ${REPL_USER} 172.16.0.0/12 scram-sha-256
host    replication ${REPL_USER} 172.16.0.0/12 scram-sha-256
hostssl replication ${REPL_USER} ${VPS2_VPN_IP}/32 scram-sha-256
host    replication ${REPL_USER} ${VPS2_VPN_IP}/32 scram-sha-256
EOF
fi
chown postgres:postgres /var/lib/postgresql/data/pg_hba.ha.conf
chmod 600 /var/lib/postgresql/data/pg_hba.ha.conf
"

# 3. Ghi tham số Replication & pg_rewind bền vững vào postgresql.auto.conf (dùng stdin để mỗi ALTER SYSTEM chạy ngoài transaction block)
docker exec -i vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 <<'SQL'
ALTER SYSTEM SET hba_file = '/var/lib/postgresql/data/pg_hba.ha.conf';
ALTER SYSTEM SET wal_level = 'logical';
ALTER SYSTEM SET max_wal_senders = 10;
ALTER SYSTEM SET max_replication_slots = 5;
ALTER SYSTEM SET wal_keep_size = '512MB';
ALTER SYSTEM SET max_slot_wal_keep_size = '2GB';
ALTER SYSTEM SET hot_standby = 'on';
ALTER SYSTEM SET wal_log_hints = 'on';
SQL

# 4. Tạo physical replication slot (idempotent)
docker exec vietqora-postgres psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "
SELECT pg_create_physical_replication_slot('${REPL_SLOT}')
WHERE NOT EXISTS (SELECT 1 FROM pg_replication_slots WHERE slot_name = '${REPL_SLOT}');
"

# 5. Khởi động lại ngắn vietqora-postgres (~3-5s) kèm override bind cổng 5432 CHỈ trên IP VPN
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod up -d --no-deps postgres minio

for i in $(seq 1 30); do
  if docker exec vietqora-postgres pg_isready -U postgres -d postgres >/dev/null 2>&1; then
    echo "-> VPS 1 PostgreSQL sẵn sàng sau khi bật cấu hình HA."
    break
  fi
  sleep 1
done

docker exec vietqora-postgres psql -U supabase_admin -d postgres -c "
SELECT name, setting FROM pg_settings
WHERE name IN ('wal_level','wal_log_hints','hot_standby','wal_keep_size','hba_file')
ORDER BY name;
"
REMOTE_VPS1

echo "=== [3/5] Khởi tạo bản sao Hot Standby trên VPS 2 bằng pg_basebackup -R ==="
ssh_vps2 bash -s -- "${VPS2_APP_DIR}" "${VPS1_VPN_IP}" "${VPS2_VPN_IP}" "${PG_REPLICATION_USER}" "${PG_REPLICATION_PASSWORD}" "${PG_REPLICATION_SLOT}" <<'REMOTE_VPS2'
set -euo pipefail
APP_DIR="$1"
VPS1_VPN_IP="$2"
VPS2_VPN_IP="$3"
REPL_USER="$4"
REPL_PW="$5"
REPL_SLOT="$6"

cd "${APP_DIR}"

if grep -q '^VPS2_VPN_IP=' deploy/.env.prod; then
  sed -i "s|^VPS2_VPN_IP=.*|VPS2_VPN_IP=${VPS2_VPN_IP}|" deploy/.env.prod
else
  printf '\nVPS2_VPN_IP=%s\n' "${VPS2_VPN_IP}" >> deploy/.env.prod
fi

# Dừng postgres trên VPS 2 (nếu đang chạy) và làm sạch volume Standby trước khi clone mới từ VPS 1
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
  --env-file deploy/.env.prod stop postgres || true

docker volume create vietqora_pg_data >/dev/null

# Chạy pg_basebackup qua container chính xác cùng phiên bản PostgreSQL 17.12
docker run --rm \
  -e "PGPASSWORD=${REPL_PW}" \
  -v vietqora_pg_data:/var/lib/postgresql/data \
  public.ecr.aws/supabase/postgres:17.12.0.012 \
  bash -c "
    set -euo pipefail
    rm -rf /var/lib/postgresql/data/* /var/lib/postgresql/data/.[!.]* || true
    pg_basebackup \
      -h '${VPS1_VPN_IP}' -p 5432 -U '${REPL_USER}' \
      -D /var/lib/postgresql/data \
      -Fp -Xs -P -R \
      -S '${REPL_SLOT}'
    printf '\nhot_standby = on\nhot_standby_feedback = on\nwal_log_hints = on\n' >> /var/lib/postgresql/data/postgresql.auto.conf
    chown -R postgres:postgres /var/lib/postgresql/data
    chmod 0700 /var/lib/postgresql/data
  "

echo "=== [4/5] Khởi động VPS 2 ở chế độ Hot Standby (chỉ chạy postgres + minio) ==="
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
  --env-file deploy/.env.prod up -d postgres minio

for i in $(seq 1 30); do
  if docker exec vietqora-postgres pg_isready -U postgres -d postgres >/dev/null 2>&1; then
    echo "-> VPS 2 Hot Standby đã sẵn sàng."
    break
  fi
  sleep 1
done
REMOTE_VPS2

echo "=== [5/5] Xác minh Streaming Replication giữa VPS 1 và VPS 2 ==="
echo "--- VPS 1 (pg_stat_replication) ---"
ssh_vps1 "docker exec vietqora-postgres psql -U supabase_admin -d postgres -c \"SELECT application_name, client_addr, state, sync_state, pg_wal_lsn_diff(sent_lsn, replay_lsn) AS replay_lag_bytes FROM pg_stat_replication;\""

echo "--- VPS 2 (pg_is_in_recovery phải là t = Hot Standby chỉ đọc) ---"
ssh_vps2 "docker exec vietqora-postgres psql -U supabase_admin -d postgres -c \"SELECT pg_is_in_recovery() AS is_standby, pg_last_wal_receive_lsn(), pg_last_wal_replay_lsn(), pg_last_xact_replay_timestamp();\""

echo "=== [Giai đoạn 2] STREAMING REPLICATION HOÀN TẤT ==="
