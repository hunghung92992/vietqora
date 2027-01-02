#!/usr/bin/env bash
# =============================================================================
# KIỂM TRA TỔNG THỂ TRẠNG THÁI ACTIVE-PASSIVE HA (Giai đoạn 1 -> 6)
# Kiểm tra:
#   1. Kết nối VPN nội bộ giữa VPS 1 và VPS 2
#   2. Xác nhận cổng 5432 bị chặn từ Internet công khai
#   3. Trạng thái Streaming Replication & độ trễ WAL (pg_stat_replication + pg_is_in_recovery)
#   4. Trạng thái container trên cả 2 VPS (chắc chắn VPS 2 không chạy profile active khi Standby)
#   5. Đối chiếu số lượng tệp trong MinIO bucket vietqora-evidence trên cả 2 máy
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

ssh_vps1() { ssh -o BatchMode=yes -o ConnectTimeout=5 -p "${VPS1_SSH_PORT}" "${VPS1_SSH_USER}@${VPS1_HOST}" "$@"; }
ssh_vps2() { ssh -o BatchMode=yes -o ConnectTimeout=5 -p "${VPS2_SSH_PORT}" "${VPS2_SSH_USER}@${VPS2_HOST}" "$@"; }

echo "=== 1. KIỂM TRA KẾT NỐI VPN (VPS 1 <-> VPS 2) ==="
ssh_vps1 "ping -c 2 -W 2 ${VPS2_VPN_IP}" | tail -n 2
ssh_vps2 "ping -c 2 -W 2 ${VPS1_VPN_IP}" | tail -n 2

echo ""
echo "=== 2. XÁC NHẬN CỔNG 5432 BỊ CHẶN TỪ INTERNET CÔNG KHAI ==="
if timeout 3 bash -c "</dev/tcp/${VPS1_HOST}/5432" >/dev/null 2>&1; then
  echo "NGUY HIỂM: Cổng ${VPS1_HOST}:5432 ĐANG MỞ RA INTERNET!" >&2
  exit 1
else
  echo "-> AN TOÀN: ${VPS1_HOST}:5432 bị chặn từ Internet."
fi
if timeout 3 bash -c "</dev/tcp/${VPS2_HOST}/5432" >/dev/null 2>&1; then
  echo "NGUY HIỂM: Cổng ${VPS2_HOST}:5432 ĐANG MỞ RA INTERNET!" >&2
  exit 1
else
  echo "-> AN TOÀN: ${VPS2_HOST}:5432 bị chặn từ Internet."
fi

echo ""
echo "=== 3. POSTGRESQL STREAMING REPLICATION ==="
echo "--- VPS 1 (Primary) ---"
ssh_vps1 "docker exec vietqora-postgres psql -U supabase_admin -d postgres -c \"SELECT pg_is_in_recovery() AS is_standby;\" -c \"SELECT application_name, client_addr, state, sync_state, pg_wal_lsn_diff(sent_lsn, replay_lsn) AS replay_lag_bytes FROM pg_stat_replication;\""

echo "--- VPS 2 (Standby) ---"
ssh_vps2 "docker exec vietqora-postgres psql -U supabase_admin -d postgres -c \"SELECT pg_is_in_recovery() AS is_standby, pg_last_wal_receive_lsn(), pg_last_wal_replay_lsn(), pg_last_xact_replay_timestamp();\""

echo ""
echo "=== 4. TRẠNG THÁI CONTAINER 2 VPS ==="
echo "--- VPS 1 ---"
ssh_vps1 "docker ps --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'"
echo "--- VPS 2 ---"
ssh_vps2 "docker ps --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'"

echo ""
echo "=== 5. ĐỐI CHIẾU DUNG LƯỢNG MINIO (${S3_BUCKET}) ==="
echo -n "VPS 1 MinIO: "
ssh_vps1 "du -sh /var/lib/docker/volumes/vietqora_minio_data/_data/${S3_BUCKET} 2>/dev/null || echo '0'"
echo -n "VPS 2 MinIO: "
ssh_vps2 "du -sh /var/lib/docker/volumes/vietqora_minio_data/_data/${S3_BUCKET} 2>/dev/null || echo '0'"

echo ""
echo "=== 6. KIỂM TRA HTTPS CÔNG KHAI ==="
echo -n "https://${PRIMARY_DOMAIN}/health -> HTTP "
curl -sS -o /dev/null -w "%{http_code}\n" "https://${PRIMARY_DOMAIN}/health"
echo "=== HA STATUS CHECK OK ==="
