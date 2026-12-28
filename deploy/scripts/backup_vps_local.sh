#!/usr/bin/env bash
# Sao lưu định kỳ (mỗi 4 giờ cho VPS thử nghiệm) khi chạy MinIO S3 trực tiếp trên VPS:
# 1. Dump & mã hóa AES-256 toàn bộ CSDL chính (public + app + manifests) trong vietqora-worker.
# 2. Dump & mã hóa AES-256 schema auth (tài khoản GoTrue).
# 3. Đóng gói & mã hóa AES-256 toàn bộ dữ liệu MinIO (ảnh minh chứng, Logo, SOP, PDF).
# Toàn bộ bản mã hóa nằm tại /var/backups/vietqora-vps (chmod 0600) để máy tính cá nhân
# tự động kéo về mỗi 4 giờ qua SFTP (deploy/scripts/sync_backups_to_pc.ps1).

set -euo pipefail
umask 077

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ENV_FILE="${ENV_FILE:-${REPO_ROOT}/deploy/.env.prod}"
HOST_BACKUP_DIR="${HOST_BACKUP_DIR:-/var/backups/vietqora-vps}"
KEEP_DAYS="${KEEP_DAYS:-14}"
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

echo "[vps-backup ${DATE_STAMP}] 1/3 Chạy backup.sh (CSDL chính + manifests) trong vietqora-worker..."
docker exec -e "DATE_STAMP=${DATE_STAMP}" vietqora-worker /usr/local/bin/vietqora-backup.sh
docker cp "vietqora-worker:/var/backups/vietqora/bundle_${DATE_STAMP}.tar.gz.enc" "${HOST_BACKUP_DIR}/db/"
docker cp "vietqora-worker:/var/backups/vietqora/bundle_${DATE_STAMP}.sha256" "${HOST_BACKUP_DIR}/db/"

echo "[vps-backup ${DATE_STAMP}] 2/3 Sao lưu mã hóa schema auth (GoTrue)..."
AUTH_ENC="${HOST_BACKUP_DIR}/db/auth_${DATE_STAMP}.dump.enc"
AUTH_SHA="${HOST_BACKUP_DIR}/db/auth_${DATE_STAMP}.sha256"
docker exec vietqora-postgres pg_dump -U postgres -d postgres --format=custom --schema=auth \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${AUTH_ENC}"
(cd "${HOST_BACKUP_DIR}/db" && sha256sum "$(basename "${AUTH_ENC}")" > "$(basename "${AUTH_SHA}")")

echo "[vps-backup ${DATE_STAMP}] 3/3 Đóng gói mã hóa kho tệp MinIO (vietqora-evidence)..."
MINIO_ENC="${HOST_BACKUP_DIR}/minio/minio_${DATE_STAMP}.tar.gz.enc"
MINIO_SHA="${HOST_BACKUP_DIR}/minio/minio_${DATE_STAMP}.sha256"
docker exec vietqora-minio sh -c "tar -czf - -C /data ." \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${MINIO_ENC}"
(cd "${HOST_BACKUP_DIR}/minio" && sha256sum "$(basename "${MINIO_ENC}")" > "$(basename "${MINIO_SHA}")")

chmod 0600 "${HOST_BACKUP_DIR}"/db/* "${HOST_BACKUP_DIR}"/minio/*

# Dọn bản cũ hơn KEEP_DAYS trên VPS (máy tính cá nhân vẫn giữ toàn bộ lịch sử bằng rclone copy)
find "${HOST_BACKUP_DIR}/db" -type f \( -name '*.enc' -o -name '*.sha256' \) -mtime +"${KEEP_DAYS}" -delete
find "${HOST_BACKUP_DIR}/minio" -type f \( -name '*.enc' -o -name '*.sha256' \) -mtime +"${KEEP_DAYS}" -delete

echo "[vps-backup ${DATE_STAMP}] BACKUP_VPS_OK -> ${HOST_BACKUP_DIR}"
