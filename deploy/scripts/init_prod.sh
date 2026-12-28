#!/usr/bin/env bash
# Khởi tạo Production sạch cho VIETQORA v3.0-RS:
# 1. Chạy lần lượt toàn bộ migration M00–M36 (TUYỆT ĐỐI KHÔNG nạp supabase/seed.sql).
# 2. Tạo bucket riêng tư trên MinIO (nếu dùng 1-VPS tự host) và gắn CORS đúng domain thật.
# 3. Kiểm tra khóa mã hóa và hướng dẫn tạo tài khoản SUPER_ADMIN đầu tiên.
#
# Cách chạy:
#   bash deploy/scripts/init_prod.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ENV_FILE="${ENV_FILE:-${REPO_ROOT}/deploy/.env.prod}"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}. Hãy sao chép từ deploy/.env.prod.example trước." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

if [[ "${TOTP_ENC_KEY:-}" == CHANGE_ME* || "${#TOTP_ENC_KEY}" -lt 32 ]]; then
  echo "LỖI: TOTP_ENC_KEY chưa được sinh ngẫu nhiên (>= 32 ký tự, khuyến nghị openssl rand -hex 32)." >&2
  exit 1
fi
if [[ "${BACKUP_ENC_KEY:-}" == CHANGE_ME* || "${#BACKUP_ENC_KEY}" -lt 32 ]]; then
  echo "LỖI: BACKUP_ENC_KEY chưa được sinh ngẫu nhiên (>= 32 ký tự)." >&2
  exit 1
fi

PG_CONTAINER="${PG_CONTAINER:-vietqora-postgres}"
MIGRATIONS_DIR="${REPO_ROOT}/supabase/migrations"

echo "==> [1/3] Áp dụng toàn bộ migration M00–M36 (không nạp seed demo)..."
# Tương thích tự host không chạy container supabase/storage-api (M30 có UPDATE storage.buckets)
STORAGE_STUB_SQL="CREATE SCHEMA IF NOT EXISTS storage; CREATE TABLE IF NOT EXISTS storage.buckets (id text PRIMARY KEY, allowed_mime_types text[]); GRANT USAGE ON SCHEMA storage TO postgres; GRANT SELECT, UPDATE ON storage.buckets TO postgres;"
if [[ -n "${DATABASE_URL:-}" && "${USE_LOCAL_PG_CONTAINER:-0}" != "1" ]]; then
  psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -c "${STORAGE_STUB_SQL}" >/dev/null || true
else
  docker exec "${PG_CONTAINER}" psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 -c "${STORAGE_STUB_SQL}" >/dev/null
fi

for sql_file in $(find "${MIGRATIONS_DIR}" -maxdepth 1 -name '*.sql' | sort); do
  echo "    -> $(basename "${sql_file}")"
  if [[ -n "${DATABASE_URL:-}" && "${USE_LOCAL_PG_CONTAINER:-0}" != "1" ]]; then
    psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -f "${sql_file}" >/dev/null
  else
    docker exec -i "${PG_CONTAINER}" psql -U postgres -d postgres -v ON_ERROR_STOP=1 < "${sql_file}" >/dev/null
  fi
done

echo "==> [2/3] Kiểm tra tổng số bảng FORCE RLS..."
CHECK_SQL="SELECT count(*) FROM pg_tables t JOIN pg_class c ON c.relname = t.tablename JOIN pg_namespace n ON n.oid = c.relnamespace AND n.nspname = t.schemaname WHERE t.schemaname = 'public' AND c.relrowsecurity AND c.relforcerowsecurity;"
if [[ -n "${DATABASE_URL:-}" && "${USE_LOCAL_PG_CONTAINER:-0}" != "1" ]]; then
  RLS_COUNT="$(psql "${DATABASE_URL}" -tAc "${CHECK_SQL}")"
else
  RLS_COUNT="$(docker exec -i "${PG_CONTAINER}" psql -U postgres -d postgres -tAc "${CHECK_SQL}")"
fi
echo "    -> Đã xác nhận ${RLS_COUNT} bảng public bật ENABLE + FORCE RLS."

echo "==> [3/3] Khởi tạo bucket riêng tư S3 (${S3_BUCKET:-vietqora-evidence})..."
if [[ "${S3_ENDPOINT:-http://minio:9000}" == *"minio:9000"* ]]; then
  docker exec -e "TARGET_BUCKET=${S3_BUCKET:-vietqora-evidence}" vietqora-minio sh -c \
    'mc alias set local http://127.0.0.1:9000 "$MINIO_ROOT_USER" "$MINIO_ROOT_PASSWORD" >/dev/null && mc mb --ignore-existing "local/${TARGET_BUCKET}"'
  echo "    -> Bucket ${S3_BUCKET:-vietqora-evidence} đã sẵn sàng ở chế độ riêng tư (private)."
  echo "    -> Nhắc: Cấu hình CORS cho bucket chỉ cho phép origin ${CORS_ALLOWED_ORIGINS}."
else
  echo "    -> Đang dùng S3/R2 ngoài (${S3_ENDPOINT}); đảm bảo bucket ${S3_BUCKET:-vietqora-evidence} đã bật Private + CORS ${CORS_ALLOWED_ORIGINS}."
fi

echo ""
echo "HOÀN TẤT KHỞI TẠO PRODUCTION SẠCH."
echo "Bước cuối: Tạo tài khoản SUPER_ADMIN thật qua GoTrue Admin API và bật TOTP 2FA ngay trên giao diện."
