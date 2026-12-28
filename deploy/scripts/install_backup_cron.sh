#!/usr/bin/env bash
# Cài đặt lịch cron sao lưu tự động 02:00 hằng ngày cho VIETQORA (có khóa flock chống chạy chồng).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BACKUP_SCRIPT="${BACKUP_SCRIPT:-${REPO_ROOT}/deploy/scripts/backup.sh}"
LOG_FILE="${BACKUP_LOG_FILE:-/var/log/vietqora-backup.log}"
CRON_SCHEDULE="${CRON_SCHEDULE:-0 2 * * *}"
CRON_TAG="# vietqora-daily-backup"
CRON_LINE="${CRON_SCHEDULE} /usr/bin/flock -n /tmp/vietqora-backup.lock /usr/bin/env bash ${BACKUP_SCRIPT} >> ${LOG_FILE} 2>&1 ${CRON_TAG}"

if [[ ! -f "${BACKUP_SCRIPT}" ]]; then
  echo "LỖI: Không tìm thấy ${BACKUP_SCRIPT}." >&2
  exit 1
fi

(crontab -l 2>/dev/null | grep -vF "${CRON_TAG}" || true; echo "${CRON_LINE}") | crontab -
echo "Đã cài đặt cron sao lưu tự động (${CRON_SCHEDULE}):"
crontab -l | grep -F "${CRON_TAG}"
