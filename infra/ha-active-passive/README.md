# VIETQORA v3.0-RS — Kiến trúc Active-Passive HA (2 VPS Chính – Phụ)

Bộ cấu hình và tự động hóa triển khai mô hình **Active-Passive trên 2 NAT VPS** cho `https://vietqora.io.vn` + `https://s3.vietqora.io.vn` với 3 cam kết cốt lõi:
- **Không mất dữ liệu** (PostgreSQL 17 Streaming Replication thời gian thực + đồng bộ MinIO S3 mỗi phút qua VPN).
- **Không xảy ra Split-Brain** (VPS 2 luôn giữ PostgreSQL ở trạng thái Hot Standby chỉ đọc và giữ `gotrue`, `vietqora-api`, `cloudflared` ở profile `active` đã tắt).
- **Không làm gián đoạn kéo dài VPS 1** (chỉ 1 nhịp restart ngắn ~3–5 giây cho `vietqora-postgres` ở Giai đoạn 2 sau khi đã backup mã hóa).

---

## Sơ đồ kiến trúc

```mermaid
flowchart LR
    U["Người dùng / Phòng XN"] -->|HTTPS| CF["Cloudflare Edge (DNS CNAME)"]
    CF -->|"Hoạt động bình thường (Active)"| T1["VPS 1: cloudflared Tunnel #1"]
    CF -.->|"Khi Failover (Chuyển CNAME)"| T2["VPS 2: cloudflared Tunnel #2 (Tắt khi Standby)"]

    subgraph VPS1["VPS 1 — Chính (Primary · 140.245.52.38:23765)"]
      T1 --> N1["Nginx -> Web + API + GoTrue"]
      N1 --> PG1["PostgreSQL 17.12 (Primary R/W)\nBind chỉ trên VPN_IP:5432"]
      N1 --> M1["MinIO S3 (vietqora-evidence)\nBind chỉ trên VPN_IP:9000"]
    end

    subgraph VPN["Mạng riêng mã hóa (Tailscale / WireGuard)"]
      PG1 ==>|"Streaming Replication (WAL)\nUser: replicator (SCRAM-SHA-256)"| PG2
      M1 ==>|"rclone sync (S3 API, cron 1 phút + flock)"| M2
    end

    subgraph VPS2["VPS 2 — Dự phòng nóng (Standby · 193.122.243.16:26044)"]
      T2 -.->|"profile: active (tắt mặc định)"| N2["Nginx -> Web + API + GoTrue"]
      PG2["PostgreSQL 17.12 (Hot Standby R/O)"]
      M2["MinIO S3 (Bản sao nóng)"]
      PG2 --> B2["standby-backup.sh (pg_dump 02:15 hằng đêm)"]
    end
```

---

## Cấu trúc thư mục `infra/ha-active-passive/`

| Tệp | Giai đoạn | Vai trò |
|---|---|---|
| `.env.example` | Chung | Mẫu biến môi trường (sao chép thành `.env` — đã có trong `.gitignore`, không commit bí mật) |
| `wireguard/wg0-vps{1,2}.conf.example` | GĐ 1 | Mẫu WireGuard thuần (nếu sau này chuyển sang VPS có IP Public mở được UDP 51820) |
| `setup-vpn.sh` | GĐ 1 | Cài Tailscale/WireGuard + khóa tường lửa UFW an toàn (luôn giữ SSH, chặn 5432/9000 công khai) |
| `postgres/{primary,standby,pg_hba}-ha.conf.example` | GĐ 2 | Cấu hình tham chiếu PostgreSQL 17 Primary, Hot Standby và `pg_hba.conf` |
| `compose/docker-compose.ha-{primary,standby}.yml` | GĐ 2 & 4 | Override Compose bind cổng 5432/9000 chỉ trên IP VPN; dùng profile `active` chống Split-Brain trên VPS 2 |
| `setup-replication.sh` | GĐ 2 | Backup VPS 1 → tạo `replicator` + slot + `wal_log_hints=on` → `pg_basebackup -R` sang VPS 2 → kiểm chứng |
| `sync-minio.sh` | GĐ 3 | Đồng bộ S3 `vietqora-evidence` từ VPS 1 → VPS 2 qua VPN (`rclone sync` + `flock` + kiểm tra Standby) |
| `standby-backup.sh` | GĐ 3 | Chạy `pg_dump` mã hóa hằng ngày trên VPS 2 để giảm tải VPS 1 (giữ 14 ngày) |
| `deploy-all.sh` | GĐ 4 | Cập nhật & build đồng bộ mã nguồn lên cả VPS 1 và VPS 2 (không tự bật app trên VPS 2 Standby) |
| `healthcheck-alert.sh` | GĐ 5 | Giám sát `/health`, trạng thái streaming, replication lag và MinIO sync → gửi cảnh báo Telegram |
| `failover-to-vps2.sh` | GĐ 5 | Nâng VPS 2 lên Primary Read/Write, bật Tunnel #2, chuyển CNAME Cloudflare và kiểm thử ghi |
| `failback-to-vps1.sh` & `failback-guide.md` | GĐ 5 | Quy trình phục hồi ngược an toàn khi VPS 1 sống lại (chống Split-Brain bằng `pg_rewind`/`pg_basebackup`) |
| `check-ha-status.sh` | GĐ 1–6 | Bảng kiểm tra nhanh VPN, tường lửa 5432, replication lag, MinIO và `/health` |
| `RUNBOOK.md` | Vận hành | Cẩm nang xử lý sự cố 1 trang + Checklist nghiệm thu Giai đoạn 6 |

---

## Thứ tự thực hiện chuẩn

1. Sao chép `.env.example` thành `.env` và điền các giá trị thật (mật khẩu replication ngẫu nhiên 32 ký tự, IP VPN, thông tin Cloudflare).
2. **Giai đoạn 1:** Chạy `bash setup-vpn.sh primary` trên VPS 1 và `bash setup-vpn.sh standby` trên VPS 2 → điền `VPS1_VPN_IP` / `VPS2_VPN_IP` vào `.env` → chạy lại để áp luật UFW chỉ cho phép `5432`/`9000` qua interface VPN.
3. **Giai đoạn 2:** Đảm bảo `/opt/vietqora` và `deploy/.env.prod` (chung khóa JWT/TOTP/S3) đã có trên VPS 2 → chạy `bash setup-replication.sh`.
4. **Giai đoạn 3:** Cài cron `sync-minio.sh` (mỗi phút) và `standby-backup.sh` (02:15 hằng đêm) trên VPS 2.
5. **Giai đoạn 4:** Nạp chứng chỉ Cloudflare Tunnel #2 vào `/opt/vietqora/deploy/cloudflared/` trên VPS 2 → chạy `bash deploy-all.sh` để build sẵn image khớp phiên bản.
6. **Giai đoạn 5:** Cài cron `healthcheck-alert.sh` (mỗi 2 phút) trên VPS 2 + kiểm thử cảnh báo Telegram.
7. **Giai đoạn 6:** Chạy `bash check-ha-status.sh` và hoàn tất checklist diễn tập trong `RUNBOOK.md`.
