# Kế hoạch Đưa VIETQORA v3.0-RS vào Hoạt động (`https://vietqora.io.vn` — 1 VPS MinIO, 0đ dịch vụ phụ)

- **Bản phát hành mục tiêu:** `tag: v3.0-golive` — đã đạt **GO** (`405` Rust tests, `25/25` pgTAP `558/558`, `96/96` bảng `FORCE RLS`, `40/40` FE unit tests, `4/4` Playwright E2E, `k6 p95 = 27.34 ms`), xem [GO_LIVE_VERIFICATION_AGY.md](../../GO_LIVE_VERIFICATION_AGY.md).
- **Tên miền:** **`https://vietqora.io.vn`** (Web/API), **`https://s3.vietqora.io.vn`** (MinIO S3 HTTPS cho upload/xem tệp), `www.vietqora.io.vn` → Redirect `301` về `https://vietqora.io.vn`.
- **VPS hiện tại:** Ubuntu 24.04.5 LTS (`x86_64`), **6 CPU · 12 GB RAM · 76 GB SSD**, IP **`140.245.52.38`**, UFW chỉ mở `22 / 80 / 443`.
- **Kho tệp & Backup (0đ, không cần thẻ Cloudflare R2):**
  - Kho tệp **MinIO S3** chạy nội bộ trên VPS (`vietqora_backend`), trình duyệt tải tệp qua `https://s3.vietqora.io.vn` (bảo toàn SigV4, dùng chung chứng chỉ wildcard `*.vietqora.io.vn`).
  - **Sao lưu 2 tầng mỗi 4 giờ:** VPS tự mã hóa AES-256 (CSDL chính + `auth` + MinIO) vào `/var/backups/vietqora-vps`, sau đó máy tính Windows tự động kéo về `E:\HUNG\VIETQORA_BACKUPS\` qua `rclone` SFTP (`deploy/scripts/sync_backups_to_pc.ps1`).
- **Bộ tệp cấu hình sẵn:**
  - `deploy/docker-compose.vps.yml`
  - `deploy/nginx/vietqora-vps.conf`
  - `deploy/.env.vps.example`
  - `deploy/scripts/gen_gotrue_es256.mjs`, `init_prod.sh`, `create_super_admin.sh`, `backup_vps_local.sh`, `install_backup_cron.sh`, `sync_backups_to_pc.ps1`

---

## Kiến trúc Triển khai trên 1 VPS (`140.245.52.38`)

```mermaid
flowchart LR
  Users["1–5 Phòng Xét nghiệm (https://vietqora.io.vn)"] --> CF["Cloudflare DNS + SSL Full Strict (Origin Cert 15 năm)"]
  CF --> Nginx["Nginx Gateway (:443 TLS + HSTS + CSP)"]
  Nginx --> Web["vietqora-web (React SPA)"]
  Nginx --> API["vietqora-api (Rust · ~63 MB RAM)"]
  Nginx -- "s3.vietqora.io.vn (SigV4 + CORS)" --> MinIO["MinIO S3 nội bộ (backend internal · 74 GB SSD)"]
  API --> DB["PostgreSQL 17 (96 bảng FORCE RLS · backend internal)"]
  API --> Auth["GoTrue ES256 JWKS (backend internal)"]
  API --> MinIO
  Worker["vietqora-worker + Cron mỗi 4h (AES-256)"] --> DB
  Worker --> MinIO
  PC["Máy tính cá nhân Windows (E:\\HUNG\\VIETQORA_BACKUPS)"] -. "rclone copy SFTP mỗi 4h (0đ)" .-> Worker
```

---

## Tiến độ 4 Chặng

### Chặng 1 — Chuẩn bị VPS, DNS Cloudflare & SSL (Đang hoàn tất)
- [x] Chuẩn hóa VPS Ubuntu 24.04.5 LTS (`6 CPU · 12 GB RAM · 76 GB SSD`), khóa UFW (`22/80/443`), cài Docker `29.10.2` + Compose `v5.8.1`.
- [x] Đổi Nameserver `vietqora.io.vn` trên Tenten → `april.ns.cloudflare.com`, `sergi.ns.cloudflare.com` (DNSSEC đã tắt).
- [x] Tạo bản ghi `A` `@`, `www`, `s3` → `140.245.52.38` (Proxied), Redirect `www` → `https://vietqora.io.vn` (301), bật SSL `Full (Strict)` + `Always Use HTTPS` + `TLS 1.2`.
- [ ] Bấm **Create** lấy Cloudflare Origin Certificate 15 năm (`fullchain.pem` & `privkey.pem`) ngay khi `vietqora.io.vn` chuyển sang `Active`.

### Chặng 2 — Dựng 7 Container trên VPS + Backup 4h về Máy tính Cá nhân
- [ ] Đẩy cấu hình `deploy/*vps*` + `backup_vps_local.sh` + `sync_backups_to_pc.ps1` lên GitHub (`tag: v3.0-golive`).
- [ ] Kéo mã nguồn về `/opt/vietqora`, đặt `fullchain.pem`/`privkey.pem`, chạy `gen_gotrue_es256.mjs` điền `deploy/.env.prod` (`chmod 600`), **sao lưu `BACKUP_ENC_KEY` & `TOTP_ENC_KEY` ra máy cá nhân**.
- [ ] Bật `postgres` + `minio` → đồng bộ `supabase_auth_admin` → bật `gotrue` → chạy `init_prod.sh` (nạp `M00–M36` sạch + tự tạo bucket `vietqora-evidence`) → dựng đủ 7 container (`up -d --build`).
- [ ] Tạo **`SUPER_ADMIN`** (`bash deploy/scripts/create_super_admin.sh`), đăng nhập bật **TOTP 2FA bắt buộc**.
- [ ] Cài cron backup 4h trên VPS (`backup_vps_local.sh`) + cài `rclone` SFTP kéo tự động mỗi 4h về `E:\HUNG\VIETQORA_BACKUPS\` (`sync_backups_to_pc.ps1 -InstallTask`).

### Chặng 3 — Chạy thử Nội bộ với 2 Lab giả
- [ ] Đăng ký 2 Lab thử (`TEST-LAB-1`, `TEST-LAB-2`) → duyệt tại `/super/labs` → kiểm tra upload/xem Logo, ảnh 2429-BYT, SOP PDF qua `https://s3.vietqora.io.vn`.
- [ ] Kiểm tra cô lập chéo 2 Lab, phân quyền 20 trang con, IQC/EQA/CAPA/2429/HIV/Lịch SSE/BI, và xác nhận bản backup đã về `E:\HUNG\VIETQORA_BACKUPS\`.

### Chặng 4 — Đưa 1–5 Phòng Xét nghiệm thật vào Hoạt động
- [ ] Onboarding từng Lab (`< 15 phút/Lab`), chạy song song sổ giấy tuần đầu, cài Uptime Monitor (UptimeRobot) báo Telegram khi VPS lỗi, và diễn tập khôi phục định kỳ hằng tháng.
