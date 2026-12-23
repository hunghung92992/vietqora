# VIETQORA `v3.0-RS` — Hạ tầng Production 1 VPS, Giám sát & Sao lưu (`5.4A`)

## 1. Kiến trúc mạng 1 VPS (Cô lập tuyệt đối CSDL & Storage)
- **Mạng `vietqora_edge`**: Chỉ có `nginx` mở cổng HTTP/HTTPS ra ngoài, định tuyến sang `web` (React SPA) và `vietqora-api` (`:3000`, hỗ trợ SSE cho `/api/v1/assistant/chat` và `/api/v1/events/stream`, khóa `/metrics`).
- **Mạng `vietqora_backend` (`internal: true`)**: Không có tuyến ra internet và **không publish port** cho `postgres` (`5432`) và `minio` (`9000/9001`). Chỉ `vietqora-api` và `vietqora-worker` giao tiếp nội bộ.
- **Mạng `vietqora_monitoring`**: `prometheus` + `blackbox-exporter` + `alertmanager` (cảnh báo Telegram) + `loki`/`promtail` (lọc Zero-PII trước khi lưu log) + `grafana`. Toàn bộ giao diện quản trị chỉ bind `127.0.0.1` (truy cập qua SSH tunnel hoặc VPN nội bộ).

## 2. Khởi chạy Production
```bash
cp deploy/.env.prod.example deploy/.env.prod
# Cập nhật đầy đủ mật khẩu DB, S3, TOTP_ENC_KEY, BACKUP_ENC_KEY, TELEGRAM_BOT_TOKEN, TELEGRAM_CHAT_ID
docker compose -f deploy/docker-compose.prod.yml --env-file deploy/.env.prod up -d --build
docker compose -f deploy/docker-compose.monitoring.yml --env-file deploy/.env.prod up -d
```

## 3. Sao lưu tự động 02:00 & Diễn tập Khôi phục 5 chiều
- **Sao lưu (Cron `0 2 * * *`):**
  ```bash
  DATABASE_URL="postgresql://..." BACKUP_ENC_KEY="..." BACKUP_DIR="/var/backups/vietqora" \
    bash deploy/scripts/backup.sh
  ```
- **Diễn tập Restore Drill 5 chiều + 3 bài kiểm thử âm tính (trên DB tạm cô lập):**
  ```bash
  ADMIN_DATABASE_URL="postgresql://postgres:postgres@127.0.0.1:54322/postgres" \
  BACKUP_ENC_KEY="..." \
  BUNDLE_ENC="/var/backups/vietqora/bundle_YYYYMMDDTHHMMSSZ.tar.gz.enc" \
  BUNDLE_SHA="/var/backups/vietqora/bundle_YYYYMMDDTHHMMSSZ.sha256" \
    bash deploy/scripts/restore_drill.sh
  ```
