#!/usr/bin/env bash
# Sao lưu định kỳ (mỗi 4 giờ cho VPS thử nghiệm) khi chạy MinIO S3 trực tiếp trên VPS:
# 1. Dump & mã hóa AES-256 toàn bộ CSDL chính (public + app) từ vietqora-postgres.
# 2. Dump & mã hóa AES-256 schema auth (tài khoản GoTrue).
# 3. Đóng gói & mã hóa AES-256 toàn bộ dữ liệu MinIO (ảnh minh chứng, Logo, SOP, PDF).
# 4. Tự động đẩy bản ĐÃ MÃ HÓA (.enc + .sha256) lên Google Drive qua rclone (nếu đã cấu hình remote `gdrive:`).
# Toàn bộ bản mã hóa cũng nằm tại /var/backups/vietqora-vps (chmod 0600) để PC cá nhân kéo về qua SFTP.

set -euo pipefail
umask 077

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ENV_FILE="${ENV_FILE:-${REPO_ROOT}/deploy/.env.prod}"
HOST_BACKUP_DIR="${HOST_BACKUP_DIR:-/var/backups/vietqora-vps}"
KEEP_DAYS="${KEEP_DAYS:-14}"
GDRIVE_REMOTE="${GDRIVE_REMOTE:-gdrive:VIETQORA_BACKUPS}"
GDRIVE_ENABLED="${GDRIVE_ENABLED:-auto}"
DATE_STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

mkdir -p "${HOST_BACKUP_DIR}/db" "${HOST_BACKUP_DIR}/minio"

echo "[vps-backup ${DATE_STAMP}] 1/4 Sao lưu mã hóa CSDL chính (public + app)..."
DB_ENC="${HOST_BACKUP_DIR}/db/vietqora_db_${DATE_STAMP}.dump.enc"
DB_SHA="${HOST_BACKUP_DIR}/db/vietqora_db_${DATE_STAMP}.sha256"
docker exec vietqora-postgres pg_dump -U postgres -d postgres --format=custom --schema=public --schema=app \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${DB_ENC}"
(cd "${HOST_BACKUP_DIR}/db" && sha256sum "$(basename "${DB_ENC}")" > "$(basename "${DB_SHA}")")

echo "[vps-backup ${DATE_STAMP}] 2/4 Sao lưu mã hóa schema auth (GoTrue)..."
AUTH_ENC="${HOST_BACKUP_DIR}/db/auth_${DATE_STAMP}.dump.enc"
AUTH_SHA="${HOST_BACKUP_DIR}/db/auth_${DATE_STAMP}.sha256"
docker exec vietqora-postgres pg_dump -U supabase_admin -d postgres --format=custom --schema=auth \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${AUTH_ENC}"
(cd "${HOST_BACKUP_DIR}/db" && sha256sum "$(basename "${AUTH_ENC}")" > "$(basename "${AUTH_SHA}")")

echo "[vps-backup ${DATE_STAMP}] 3/4 Đóng gói mã hóa kho tệp MinIO (vietqora-evidence)..."
MINIO_ENC="${HOST_BACKUP_DIR}/minio/minio_${DATE_STAMP}.tar.gz.enc"
MINIO_SHA="${HOST_BACKUP_DIR}/minio/minio_${DATE_STAMP}.sha256"
docker run --rm -v vietqora_minio_data:/data:ro alpine:3.21 tar -czf - -C /data . \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${MINIO_ENC}"
(cd "${HOST_BACKUP_DIR}/minio" && sha256sum "$(basename "${MINIO_ENC}")" > "$(basename "${MINIO_SHA}")")

chmod 0600 "${HOST_BACKUP_DIR}"/db/* "${HOST_BACKUP_DIR}"/minio/*

echo "[vps-backup ${DATE_STAMP}] 4/4 Đồng bộ bản mã hóa lên Google Drive (${GDRIVE_REMOTE})..."
GDRIVE_NAME="${GDRIVE_REMOTE%%:*}:"
if [[ "${GDRIVE_ENABLED}" == "0" ]]; then
  echo "[vps-backup ${DATE_STAMP}] Bỏ qua Google Drive (GDRIVE_ENABLED=0)."
elif command -v rclone >/dev/null 2>&1 && rclone listremotes 2>/dev/null | grep -Fxq "${GDRIVE_NAME}"; then
  rclone copy "${DB_ENC}" "${GDRIVE_REMOTE}/db/" --transfers 2
  rclone copy "${DB_SHA}" "${GDRIVE_REMOTE}/db/" --transfers 2
  rclone copy "${AUTH_ENC}" "${GDRIVE_REMOTE}/db/" --transfers 2
  rclone copy "${AUTH_SHA}" "${GDRIVE_REMOTE}/db/" --transfers 2
  rclone copy "${MINIO_ENC}" "${GDRIVE_REMOTE}/minio/" --transfers 2
  rclone copy "${MINIO_SHA}" "${GDRIVE_REMOTE}/minio/" --transfers 2
  echo "[vps-backup ${DATE_STAMP}] SYNC_GDRIVE_OK -> ${GDRIVE_REMOTE}"
elif [[ "${GDRIVE_ENABLED}" == "1" ]]; then
  echo "LỖI: GDRIVE_ENABLED=1 nhưng chưa cấu hình remote rclone '${GDRIVE_NAME}'." >&2
  exit 1
else
  echo "[vps-backup ${DATE_STAMP}] Chưa cấu hình remote '${GDRIVE_NAME}' trên VPS — chỉ lưu cục bộ tại ${HOST_BACKUP_DIR}."
fi

# Dọn bản cũ hơn KEEP_DAYS trên VPS (bản trên Google Drive và PC cá nhân vẫn được giữ nguyên)
find "${HOST_BACKUP_DIR}/db" -type f \( -name '*.enc' -o -name '*.sha256' \) -mtime +"${KEEP_DAYS}" -delete
find "${HOST_BACKUP_DIR}/minio" -type f \( -name '*.enc' -o -name '*.sha256' \) -mtime +"${KEEP_DAYS}" -delete

echo "[vps-backup ${DATE_STAMP}] BACKUP_VPS_OK -> ${HOST_BACKUP_DIR}"
