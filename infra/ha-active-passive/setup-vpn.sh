#!/usr/bin/env bash
# =============================================================================
# GIAI ĐOẠN 1 — Thiết lập mạng riêng mã hóa giữa 2 VPS & khóa tường lửa UFW
# Hỗ trợ:
#   - VPN_MODE=tailscale (khuyên dùng cho 2 NAT VPS — dùng lõi WireGuard tự xuyên NAT)
#   - VPN_MODE=wireguard (dùng khi ít nhất 1 VPS có IP Public mở được cổng UDP)
#
# Cách chạy trên từng VPS (hoặc chạy từ máy quản trị với --remote):
#   bash setup-vpn.sh primary   # chạy trên VPS 1 (hoặc thêm --apply-ufw)
#   bash setup-vpn.sh standby   # chạy trên VPS 2
# =============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${ENV_FILE:-${SCRIPT_DIR}/.env}"

if [[ -f "${ENV_FILE}" ]]; then
  set -a
  # shellcheck source=/dev/null
  source "${ENV_FILE}"
  set +a
fi

ROLE="${1:-}"
if [[ "${ROLE}" != "primary" && "${ROLE}" != "standby" ]]; then
  echo "Cách dùng: $0 <primary|standby>" >&2
  exit 1
fi

VPN_MODE="${VPN_MODE:-tailscale}"
VPN_IFACE="${VPN_IFACE:-tailscale0}"
WG_PORT="${WG_PORT:-51820}"
SSH_LOCAL_PORT="${SSH_LOCAL_PORT:-22}"

echo "=== [Giai đoạn 1] Chuẩn bị VPN (${VPN_MODE}) và UFW cho node: ${ROLE} ==="

# 1. Cài đặt công cụ VPN
if [[ "${VPN_MODE}" == "tailscale" ]]; then
  if ! command -v tailscale >/dev/null 2>&1; then
    echo "-> Cài đặt Tailscale (lõi WireGuard xuyên NAT)..."
    curl -fsSL https://tailscale.com/install.sh | sh
  fi
  systemctl enable --now tailscaled
  if ! tailscale ip -4 >/dev/null 2>&1; then
    echo ""
    echo ">>> CẦN XÁC THỰC TAILSCALE TRÊN NODE ${ROLE}:"
    echo "    Chạy lệnh: tailscale up --hostname=vietqora-${ROLE}"
    echo "    (Hoặc với Auth Key: tailscale up --hostname=vietqora-${ROLE} --authkey=tskey-auth-...)"
    echo "    Sau khi có IP 100.x.y.z, điền vào .env (VPS1_VPN_IP / VPS2_VPN_IP) rồi chạy lại script này để khóa UFW."
    exit 0
  fi
  MY_VPN_IP="$(tailscale ip -4 | head -n1)"
  echo "-> Tailscale đã kết nối: ${MY_VPN_IP} (interface ${VPN_IFACE})"
elif [[ "${VPN_MODE}" == "wireguard" ]]; then
  VPN_IFACE="wg0"
  if ! command -v wg >/dev/null 2>&1; then
    echo "-> Cài đặt WireGuard..."
    apt-get update -qq && apt-get install -y -qq wireguard wireguard-tools
  fi
  if [[ ! -f /etc/wireguard/wg0.conf ]]; then
    echo "LỖI: Chưa có /etc/wireguard/wg0.conf. Hãy tạo từ wireguard/wg0-vps1.conf.example hoặc wg0-vps2.conf.example (chmod 600)." >&2
    exit 1
  fi
  chmod 600 /etc/wireguard/wg0.conf
  systemctl enable --now wg-quick@wg0
  MY_VPN_IP="$(ip -4 -o addr show dev wg0 | awk '{print $4}' | cut -d/ -f1 | head -n1)"
  echo "-> WireGuard đã hoạt động: ${MY_VPN_IP} (interface wg0)"
else
  echo "LỖI: VPN_MODE không hợp lệ (${VPN_MODE}). Chỉ nhận tailscale hoặc wireguard." >&2
  exit 1
fi

# 2. Cấu hình tường lửa UFW AN TOÀN (LUÔN mở SSH trước khi kích hoạt!)
if ! command -v ufw >/dev/null 2>&1; then
  apt-get update -qq && apt-get install -y -qq ufw
fi

PEER_VPN_IP=""
if [[ "${ROLE}" == "primary" ]]; then
  PEER_VPN_IP="${VPS2_VPN_IP:-}"
else
  PEER_VPN_IP="${VPS1_VPN_IP:-}"
fi

echo "-> Khóa tường lửa UFW (ưu tiên giữ mở SSH port ${SSH_LOCAL_PORT}/tcp để chống tự khóa)..."
ufw allow "${SSH_LOCAL_PORT}/tcp" comment "SSH Admin (chong tu khoa)"
ufw allow 80/tcp comment "HTTP"
ufw allow 443/tcp comment "HTTPS"

if [[ "${VPN_MODE}" == "wireguard" ]]; then
  ufw allow "${WG_PORT}/udp" comment "WireGuard VPN"
else
  ufw allow 41641/udp comment "Tailscale direct UDP"
fi

# Cấm tuyệt đối 5432 và 9000 từ Internet công khai
ufw deny in on "$(ip route show default | awk '{print $5; exit}')" to any port 5432 proto tcp comment "Block public Postgres 5432" || true
ufw deny in on "$(ip route show default | awk '{print $5; exit}')" to any port 9000 proto tcp comment "Block public MinIO 9000" || true

# Chỉ cho phép đúng IP VPN của VPS đối tác truy cập 5432 (Postgres) & 9000 (MinIO S3 sync) trên interface VPN
if [[ -n "${PEER_VPN_IP}" && "${PEER_VPN_IP}" != 100.x.* ]]; then
  ufw allow in on "${VPN_IFACE}" from "${PEER_VPN_IP}" to any port 5432 proto tcp comment "HA Postgres Replication over VPN"
  ufw allow in on "${VPN_IFACE}" from "${PEER_VPN_IP}" to any port 9000 proto tcp comment "HA MinIO S3 Sync over VPN"
  echo "-> Đã mở 5432/tcp và 9000/tcp CHỈ cho ${PEER_VPN_IP} trên ${VPN_IFACE}"
else
  echo "CẢNH BÁO: Chưa điền IP VPN thực của VPS đối tác trong .env -> tạm chưa thêm rule 5432/9000 trên ${VPN_IFACE}."
fi

ufw --force enable
ufw status verbose
echo "=== [Giai đoạn 1] HOÀN TẤT trên ${ROLE} (VPN IP: ${MY_VPN_IP}) ==="
