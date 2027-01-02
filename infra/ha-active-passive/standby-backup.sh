#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 3B — Sao lưu pg_dump hằng ngày trên VPS 2 (Hot Standby) để giảm tải VPS 1
# Lưu nén + mã hóa AES-256 tại /var/backups/vietqora-standby, giữ 14 ngày gần nhất.
#
# Cài cron trên VPS 2 (02:15 mỗi đêm):
#   15 2 * * * /opt/vietqora/infra/ha-active-passive/standby-backup.sh >> /var/log/vietqora-standby-backup.log 2>&1
# =============================================================================
set -euo pipefail
umask 077

APP_DIR="${APP_DIR:-/opt/vietqora}"
ENV_FILE="${ENV_FILE:-${APP_DIR}/deploy/.env.prod}"
BACKUP_DIR="${BACKUP_DIR:-/var/backups/vietqora-standby}"
KEEP_DAYS="${KEEP_DAYS:-7}"
DATE_STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

: "${BACKUP_ENC_KEY:?Thiếu BACKUP_ENC_KEY trong deploy/.env.prod}"

mkdir -p "${BACKUP_DIR}"
OUT_FILE="${BACKUP_DIR}/vietqora_full_${DATE_STAMP}.dump.enc"
SHA_FILE="${BACKUP_DIR}/vietqora_full_${DATE_STAMP}.sha256"

# Dump trực tiếp từ Hot Standby (không ảnh hưởng hiệu năng VPS 1)
docker exec vietqora-postgres pg_dump -U supabase_admin -d postgres \
  --format=custom --compress=6 --schema=public --schema=app --schema=auth \
  | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass env:BACKUP_ENC_KEY -out "${OUT_FILE}"

(cd "${BACKUP_DIR}" && sha256sum "$(basename "${OUT_FILE}")" > "$(basename "${SHA_FILE}")")
chmod 0600 "${OUT_FILE}" "${SHA_FILE}"

# Dọn bản cũ hơn KEEP_DAYS (mặc định 14 ngày)
find "${BACKUP_DIR}" -type f \( -name '*.dump.enc' -o -name '*.sha256' \) -mtime +"${KEEP_DAYS}" -delete

echo "[$(date -u +%Y-%m-%dT%H:%M:%SZ)] STANDBY_BACKUP_OK -> ${OUT_FILE}"
