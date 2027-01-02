#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 4 — Triển khai đồng bộ mã nguồn lên CẢ VPS 1 (Primary) và VPS 2 (Standby)
# Đảm bảo 2 máy luôn chạy CÙNG phiên bản image `vietqora-api` & `vietqora-web`
# mà KHÔNG bao giờ khởi chạy `active` profile trên VPS 2 khi đang là Standby.
#
# Cách dùng:
#   bash deploy-all.sh [git_branch_hoac_tag]
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"
GIT_REF="${1:-feat/v3-rs-architecture}"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "LỖI: Không tìm thấy ${ENV_FILE}." >&2
  exit 1
fi

set -a
# shellcheck source=/dev/null
source "${ENV_FILE}"
set +a

: "${VPS1_HOST:?}" "${VPS1_SSH_PORT:?}" "${VPS1_SSH_USER:?}" "${VPS1_APP_DIR:?}"
: "${VPS2_HOST:?}" "${VPS2_SSH_PORT:?}" "${VPS2_SSH_USER:?}" "${VPS2_APP_DIR:?}"

ssh_vps1() { ssh -o BatchMode=yes -p "${VPS1_SSH_PORT}" "${VPS1_SSH_USER}@${VPS1_HOST}" "$@"; }
ssh_vps2() { ssh -o BatchMode=yes -p "${VPS2_SSH_PORT}" "${VPS2_SSH_USER}@${VPS2_HOST}" "$@"; }

echo "=== [1/2] Cập nhật & build đồng bộ trên VPS 1 (PRIMARY — ${GIT_REF}) ==="
ssh_vps1 bash -s -- "${VPS1_APP_DIR}" "${GIT_REF}" <<'REMOTE_1'
set -euo pipefail
cd "$1"
git fetch --all --tags
git checkout "$2"
git pull --ff-only origin "$2" || true
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod up -d --no-deps --build vietqora-api web
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod restart nginx

for i in $(seq 1 30); do
  if curl -sf http://127.0.0.1:8080/health >/dev/null 2>&1; then
    echo "-> VPS 1 /health OK ($(git rev-parse --short HEAD))"
    exit 0
  fi
  sleep 2
done
echo "LỖI: VPS 1 không đạt /health sau khi deploy!" >&2
exit 1
REMOTE_1

echo "=== [2/2] Truyền image runtime đã build (~60MB nén) từ VPS 1 sang VPS 2 (KHÔNG biên dịch trên VPS 2 để tiết kiệm RAM/đĩa 8GB) ==="
ssh_vps1 "docker save vietqora-vietqora-api:latest vietqora-web:latest | gzip -1" \
  | ssh_vps2 "gunzip | docker load"

ssh_vps2 bash -s -- "${VPS2_APP_DIR}" "${GIT_REF}" <<'REMOTE_2'
set -euo pipefail
cd "$1"
git fetch --all --tags || true
git checkout "$2" || true
git pull --ff-only origin "$2" || true
docker image prune -f >/dev/null 2>&1 || true

IS_STANDBY="$(docker exec vietqora-postgres psql -U supabase_admin -d postgres -tAc "SELECT pg_is_in_recovery();" 2>/dev/null || echo "t")"
if [[ "${IS_STANDBY}" == "t" ]]; then
  echo "-> VPS 2 (Standby) đã nạp sẵn image khớp 100% VPS 1 (giữ nguyên trạng thái Standby an toàn, không bật profile active)."
else
  echo "CẢNH BÁO: VPS 2 đang ở chế độ ACTIVE (đã promote) -> khởi động lại dịch vụ trên VPS 2 bằng image mới."
  docker compose -f deploy/docker-compose.tunnel.yml \
    -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
    --env-file deploy/.env.prod --profile active up -d --no-deps --no-build vietqora-api web
  docker compose -f deploy/docker-compose.tunnel.yml \
    -f infra/ha-active-passive/compose/docker-compose.ha-standby.yml \
    --env-file deploy/.env.prod --profile active restart nginx
fi
REMOTE_2

echo "=== DEPLOY ĐỒNG BỘ 2 VPS HOÀN TẤT ==="
