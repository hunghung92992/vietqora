#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 3A — Đồng bộ kho tệp minh chứng MinIO S3 (VPS 1 -> VPS 2) qua VPN
# Lý do dùng S3 API (`rclone sync`) thay vì `rsync` thẳng vào thư mục volume:
#   - MinIO ghi metadata `xl.meta` song song khi có upload; `rsync` tầng ổ đĩa dễ gây
#     hỏng cấu trúc erasure/xl.meta.
#   - `rclone sync` ở tầng S3 qua mạng VPN mã hóa bảo toàn 100% tính toàn vẹn đối tượng
#     và dùng `flock` để không bao giờ chạy chồng chéo.
#
# Cài cron trên VPS 2 (chạy mỗi 1 phút):
#   * * * * * /opt/vietqora/infra/ha-active-passive/sync-minio.sh >> /var/log/vietqora-minio-sync.log 2>&1
# =============================================================================
set -euo pipefail
umask 077

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"
LOCK_FILE="/var/lock/vietqora-minio-sync.lock"
STAMP_FILE="/var/run/vietqora-minio-sync.lastok"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

: "${VPS1_VPN_IP:?}" "${VPS2_VPN_IP:?}" "${S3_BUCKET:?}" "${S3_ACCESS_KEY:?}" "${S3_SECRET_KEY:?}"

# Chống chạy chồng chéo khi có tệp video/PDF dung lượng lớn đang đồng bộ
exec 9>"${LOCK_FILE}"
if ! flock -n 9; then
  exit 0
fi

# CHỐNG SPLIT-BRAIN: Chỉ đồng bộ chiều VPS 1 -> VPS 2 khi VPS 2 vẫn đang là Hot Standby!
IS_STANDBY="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_is_in_recovery();" 2>/dev/null || echo "unknown")"
if [[ "${IS_STANDBY}" != "t" ]]; then
  echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] BỎ QUA đồng bộ MinIO: VPS 2 không còn ở chế độ Standby (pg_is_in_recovery=${IS_STANDBY}) — tránh ghi đè dữ liệu mới sau Failover!"
  exit 0
fi

if ! command -v rclone >/dev/null 2>&1; then
  echo "LỖI: Chưa cài rclone trên VPS 2. Cài nhanh bằng: curl -fsSL https://rclone.org/install.sh | sudo bash" >&2
  exit 1
fi

# Tạo cấu hình rclone tạm trong RAM (/tmp) có quyền 0600 rồi xóa ngay khi kết thúc
TMP_CONF="$(mktemp /tmp/vietqora-rclone-XXXXXX.conf)"
trap 'rm -f "${TMP_CONF}"' EXIT
chmod 600 "${TMP_CONF}"

cat > "${TMP_CONF}" <<EOF
[vps1_minio]
type = s3
provider = Minio
env_auth = false
access_key_id = ${S3_ACCESS_KEY}
secret_access_key = ${S3_SECRET_KEY}
endpoint = http://${VPS1_VPN_IP}:9000
region = us-east-1

[vps2_minio]
type = s3
provider = Minio
env_auth = false
access_key_id = ${S3_ACCESS_KEY}
secret_access_key = ${S3_SECRET_KEY}
endpoint = http://${VPS2_VPN_IP}:9000
region = us-east-1
EOF

# Bảo đảm bucket tồn tại trên VPS 2
rclone --config "${TMP_CONF}" mkdir "vps2_minio:${S3_BUCKET}" >/dev/null 2>&1 || true

# Đồng bộ 1 chiều VPS 1 -> VPS 2 qua VPN
rclone --config "${TMP_CONF}" sync \
  "vps1_minio:${S3_BUCKET}" \
  "vps2_minio:${S3_BUCKET}" \
  --transfers 4 \
  --checkers 8 \
  --fast-list \
  --contimeout 10s \
  --timeout 60s \
  --retries 2

date -u +%s > "${STAMP_FILE}"
echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] MINIO_SYNC_OK (${S3_BUCKET}: ${VPS1_VPN_IP} -> ${VPS2_VPN_IP})"
