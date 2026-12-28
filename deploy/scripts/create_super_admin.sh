#!/usr/bin/env bash
# Tạo tài khoản SUPER_ADMIN thật đầu tiên trên OCI Always Free (không lưu mật khẩu vào shell history).
# Cách chạy sau khi docker-compose.oci-free.yml đã chạy và init_prod.sh hoàn tất:
#   bash deploy/scripts/create_super_admin.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
ENV_FILE="${ENV_FILE:-${REPO_ROOT}/deploy/.env.prod}"
PG_CONTAINER="${PG_CONTAINER:-vietqora-postgres}"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

read -r -p "Email SUPER_ADMIN (VD: admin@vietqora.io.vn): " ADMIN_EMAIL
read -r -p "Họ và tên: " ADMIN_NAME
read -r -p "Mã nhân viên (VD: SUP001): " ADMIN_CODE
read -r -s -p "Mật khẩu (>= 12 ký tự): " ADMIN_PASS
echo ""
read -r -s -p "Nhập lại mật khẩu: " ADMIN_PASS2
echo ""

if [[ "${ADMIN_PASS}" != "${ADMIN_PASS2}" || "${#ADMIN_PASS}" -lt 12 ]]; then
  echo "LỖI: Mật khẩu không khớp hoặc ngắn hơn 12 ký tự." >&2
  exit 1
fi

# 1. Tạo user qua GoTrue Admin API bên trong mạng Docker backend
PAYLOAD="$(jq -nc \
  --arg email "${ADMIN_EMAIL}" \
  --arg password "${ADMIN_PASS}" \
  --arg full_name "${ADMIN_NAME}" \
  --arg emp_code "${ADMIN_CODE}" \
  '{email:$email,password:$password,email_confirm:true,user_metadata:{full_name:$full_name,employee_code:$emp_code}}')"

RESP="$(docker exec -i vietqora-nginx wget -qO- \
  --header="Content-Type: application/json" \
  --header="apikey: ${SUPABASE_SECRET_KEY}" \
  --header="Authorization: Bearer ${SUPABASE_SECRET_KEY}" \
  --post-data="${PAYLOAD}" \
  "http://127.0.0.1:54321/auth/v1/admin/users")"

USER_ID="$(printf '%s' "${RESP}" | jq -r '.id // empty')"
if [[ -z "${USER_ID}" ]]; then
  echo "LỖI: Không tạo được tài khoản trên GoTrue." >&2
  exit 1
fi

# 2. Tạo tenant SYSTEM (nếu chưa có) và gắn bản ghi SUPER_ADMIN 1-1 trong public.users
docker exec -i "${PG_CONTAINER}" psql -U supabase_admin -d postgres -v ON_ERROR_STOP=1 \
  -v uid="${USER_ID}" \
  -v email="${ADMIN_EMAIL}" \
  -v name="${ADMIN_NAME}" \
  -v code="${ADMIN_CODE}" <<'SQL'
BEGIN;
SELECT set_config('app.is_super', 'true', true),
       set_config('app.current_user_id', :'uid', true);

INSERT INTO public.tenants (
  id, code, name, status, plan_code, max_users, storage_quota_gb, settings_json,
  owner_user_id, approved_by, approved_at
) VALUES (
  '00000000-0000-4000-8000-000000000001',
  'SYSTEM',
  'VietQora Platform Administration',
  'ACTIVE',
  'PERPETUAL',
  100,
  500,
  '{"auto_lock_minutes":30,"require_2fa":true}'::jsonb,
  NULL,
  NULL,
  now()
) ON CONFLICT (id) DO NOTHING;

INSERT INTO public.users (
  id, tenant_id, email, employee_code, full_name, role,
  permission_flags, scoped_permissions, is_active
) VALUES (
  :'uid'::uuid,
  '00000000-0000-4000-8000-000000000001',
  :'email',
  :'code',
  :'name',
  'SUPER_ADMIN',
  ARRAY[
    'VIEW_INVENTORY_FINANCIAL','EMERGENCY_UNLOCK_HARDLOCK','REOPEN_LOCKED_PERIOD',
    'APPROVE_VALIDATION_DOSSIER','MANAGE_LIS_BRIDGE_SANDBOX',
    'EXPORT_RAW_BI_DATA','VIEW_EXPORT_AUDIT_LOGS'
  ]::text[],
  '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"hiv_drawers":[1,2,3,4,5,6,7,8],"knowledge_mods":["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],"documents_editor":true,"validation_guide_editor":true}'::jsonb,
  true
) ON CONFLICT (id) DO NOTHING;

UPDATE public.tenants
SET owner_user_id = COALESCE(owner_user_id, :'uid'::uuid),
    approved_by = COALESCE(approved_by, :'uid'::uuid)
WHERE id = '00000000-0000-4000-8000-000000000001';

COMMIT;
SQL

echo "HOÀN TẤT: Đã tạo SUPER_ADMIN (${ADMIN_EMAIL} / ${ADMIN_CODE}, id=${USER_ID})."
echo "Hãy đăng nhập ngay tại ${PUBLIC_APP_URL:-https://vietqora.io.vn}/login và bật TOTP 2FA bắt buộc!"
