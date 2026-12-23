# VIETQORA `v3.0-RS` — Sơ đồ Kiến trúc 3 Tầng & C4 (`docs/06-design/`)

Bộ sơ đồ Excalidraw trong thư mục này được **sinh tự động từ code thật** qua script [generate_architecture.py](../../scripts/diagrams/generate_architecture.py) (khối `DATA` duy nhất ở đầu tệp, kèm bộ kiểm tra hình học tự động chặn tràn chữ và đè hộp).

## 1. Danh sách sơ đồ
- **`module-3-tang.excalidraw`** — Kiến trúc 3 tầng:
  - **Tầng 1 (Frontend):** React 19 SPA (`10` phân hệ chuẩn `web/src/features/*` + `6` màn hình cũ chờ gói `5.4C` gom đồng nhất + nền tảng `AppShell`/`AutoLock`/`RBAC 3 lớp`).
  - **Tầng 2 (Backend):** Đủ `9/9` Rust crates (`#![forbid(unsafe_code)]`, `vietqora-api`, `calc-engine`, `db`, `domain`, `storage`, `reports`, `worker`, `edge-bridge`, `lis-sim`) + Sidecar `LangBot` MCP Read-Only.
  - **Tầng 3 (Infra 1 VPS):** Nginx Edge Gateway → mạng `vietqora_backend` (`internal: true`, không publish port PostgreSQL 17 / MinIO S3) + Monitoring (`Prometheus`, `Blackbox`, `Alertmanager -> Telegram`, `Loki/Promtail Zero-PII`, `Grafana`) + Backup 02:00 AES-256.
- **`c4-ngu-canh.excalidraw`** — Sơ đồ C4 Mức 1 (6 tác nhân/hệ thống ngoài), C4 Mức 2 (7 container trong ranh giới 1 VPS) và cây thư mục thực tế của repo.

## 2. Quy ước hiển thị
- **Viền liền (`solid`)**: Thành phần đã triển khai và kiểm chứng trong codebase.
- **Viền nét đứt (`dashed`)**: Thành phần bên ngoài/tuỳ chọn (LLM API, TLS Cloudflare/Certbot, Cold S3 ngoài VPS) hoặc hạng mục dự kiến dọn trong `5.4C`.

## 3. Cách mở & tái sinh
- Mở trực tiếp bằng [excalidraw.com](https://excalidraw.com) (`Open`) hoặc extension **Excalidraw** trong VS Code.
- Khi thay đổi cấu trúc module/infra, chỉ cần cập nhật khối `DATA` ở đầu script và chạy:
  ```bash
  python3 scripts/diagrams/generate_architecture.py
  ```
