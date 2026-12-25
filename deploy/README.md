# Triển khai Production VIETQORA v3.0-RS

## 1. Chuẩn bị chung (bắt buộc trước Go-Live)
1. Sao chép mẫu biến môi trường và sinh bí mật ngẫu nhiên:
   ```bash
   cp deploy/.env.prod.example deploy/.env.prod
   openssl rand -hex 32   # dùng cho TOTP_ENC_KEY
   openssl rand -hex 32   # dùng cho BACKUP_ENC_KEY
   openssl rand -hex 32   # dùng cho GOTRUE_JWT_SECRET (chế độ 1-VPS)
   ```
2. Đặt chứng chỉ SSL/TLS (`fullchain.pem` và `privkey.pem`, hỗ trợ cả domain chính và `s3.<domain>` nếu tự host MinIO) vào `deploy/nginx/certs/`.
3. Kiểm tra `TRUSTED_PROXY_IPS=172.16.0.0/12` (đã hỗ trợ cả CIDR IPv4/IPv6 lẫn IP đơn) và `CORS_ALLOWED_ORIGINS=https://<domain>`.

## 2. Chọn mô hình triển khai

### Phương án A — 1 VPS tự chủ hoàn toàn (Postgres + GoTrue + MinIO nội bộ)
```bash
docker compose -f deploy/docker-compose.prod.yml --env-file deploy/.env.prod up -d --build
bash deploy/scripts/init_prod.sh
```
- `postgres`, `gotrue`, `minio` bị khóa chặt trong mạng `vietqora_backend` (`internal: true`), không mở port ra internet.
- Trình duyệt tải/xem tệp qua `S3_PUBLIC_ENDPOINT=https://s3.<domain>` (Nginx HTTPS chuyển tiếp nguyên vẹn `Host` và URI cho chữ ký AWS SigV4).

### Phương án B — Dùng Supabase Cloud / Cloudflare R2 (VPS chỉ chạy app)
Điền `DATABASE_URL`, `SUPABASE_URL`, `S3_ENDPOINT`, `S3_PUBLIC_ENDPOINT` trong `deploy/.env.prod`, rồi chạy:
```bash
docker compose -f deploy/docker-compose.cloud.yml --env-file deploy/.env.prod up -d --build
bash deploy/scripts/init_prod.sh
```

## 3. Giám sát & Sao lưu tự động
- Khởi chạy giám sát (chỉ bind `127.0.0.1`, Promtail không mount `/var/run/docker.sock`):
  ```bash
  docker compose -f deploy/docker-compose.monitoring.yml --env-file deploy/.env.prod up -d
  ```
- Bật sao lưu mã hóa AES-256-GCM hằng đêm lúc `02:00` và diễn tập khôi phục 5 chiều:
  ```bash
  bash deploy/scripts/install_backup_cron.sh
  bash deploy/scripts/restore_drill.sh
  ```
- Tuyệt đối **không chạy `supabase/seed.sql`** trên môi trường production; tạo `SUPER_ADMIN` thật và bật TOTP 2FA ngay sau khi khởi tạo.
