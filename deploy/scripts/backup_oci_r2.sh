#!/usr/bin/env bash
# Sao lưu 02:00 hằng đêm cho OCI Always Free (0đ/tháng):
# 1. Chạy backup.sh (public + app + manifests + AES-256 + SHA-256) trong vietqora-worker.
# 2. Sao lưu thêm schema auth (tài khoản GoTrue) được mã hóa AES-256 để khôi phục trọn vẹn 100% khi đổi VPS.
# 3. Đẩy toàn bộ bản mã hóa sang bucket Cloudflare R2 riêng tư (`r2backup:vietqora-backups`) qua rclone.
# 4. Dọn bản cũ hơn 30 ngày trên đĩa cục bộ (bản off-site trên R2 giữ theo retention policy).

set -euo pipefail
umask 077

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ENV_FILE="${ENV_FILE:-${REPO_ROOT}/deploy/.env.prod}"
RCLONE_REMOTE="${RCLONE_REMOTE:-r2backup:vietqora-backups}"
HOST_BACKUP_DIR="${HOST_BACKUP_DIR:-/var/backups/vietqora-oci}"
DATE_STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

mkdir -p "${HOST_BACKUP_DIR}"

echo "[oci-backup ${DATE_STAMP}] 1/3 Chạy backup.sh trong vietqora-worker..."
docker exec -e "DATE_STAMP=${DATE_STAMP}" vietqora-worker /usr/local/bin/vietqora-backup.sh

# Trích xuất 2 tệp vừa tạo từ volume container ra thư mục cục bộ có giới hạn quyền 0600
docker cp "vietqora-worker:/var/backups/vietqora/bundle_${DATE_STAMP}.tar.gz.enc" "${HOST_BACKUP_DIR}/"
docker cp "vietqora-worker:/var/backups/vietqora/bundle_${DATE_STAMP}.sha256" "${HOST_BACKUP_DIR}/"

echo "[oci-backup ${DATE_STAMP}] 2/3 Sao lưu mã hóa schema auth (GoTrue)..."
AUTH_ENC="${HOST_BACKUP_DIR}/auth_${DATE_STAMP}.dump.enc"
AUTH_SHA="${HOST_BACKUP_DIR}/auth_${DATE_STAMP}.sha256"
docker exec vietqora-postgres pg_dump -U postgres -d postgres --format=custom --schema=auth \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${AUTH_ENC}"
(cd "${HOST_BACKUP_DIR}" && sha256sum "$(basename "${AUTH_ENC}")" > "$(basename "${AUTH_SHA}")")
chmod 0600 "${HOST_BACKUP_DIR}"/*.enc "${HOST_BACKUP_DIR}"/*.sha256

echo "[oci-backup ${DATE_STAMP}] 3/3 Đồng bộ bản mã hóa lên Cloudflare R2 (${RCLONE_REMOTE})..."
if command -v rclone >/dev/null 2>&1; then
  rclone copy "${HOST_BACKUP_DIR}/bundle_${DATE_STAMP}.tar.gz.enc" "${RCLONE_REMOTE}/${DATE_STAMP}/"
  rclone copy "${HOST_BACKUP_DIR}/bundle_${DATE_STAMP}.sha256" "${RCLONE_REMOTE}/${DATE_STAMP}/"
  rclone copy "${AUTH_ENC}" "${RCLONE_REMOTE}/${DATE_STAMP}/"
  rclone copy "${AUTH_SHA}" "${RCLONE_REMOTE}/${DATE_STAMP}/"
  echo "[oci-backup ${DATE_STAMP}] SYNC_R2_OK"
else
  echo "CẢNH BÁO: chưa cài rclone — bản backup chỉ mới nằm cục bộ tại ${HOST_BACKUP_DIR}" >&2
fi

# Dọn tệp cục bộ cũ hơn 30 ngày
find "${HOST_BACKUP_DIR}" -type f \( -name '*.enc' -o -name '*.sha256' \) -mtime +30 -delete
