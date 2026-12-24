# VIETQORA Load Testing (`oha` & `k6`)

> **CẢNH BÁO AN TOÀN BẮT BUỘC:**
> Bộ test tải này **CHỈ ĐƯỢC PHÉP CHẠY TRÊN LOCAL (`http://127.0.0.1:*` / `http://localhost:*`) HOẶC MÔI TRƯỜNG STAGING ĐƯỢC PHÊ DUYỆT VỚI DỮ LIỆU GIẢ (SEED)**.
> **TUYỆT ĐỐI KHÔNG CHẠY TRÊN MÔI TRƯỜNG PRODUCTION / BẢN THẬT.**

## 1. Kiểm tra nhanh bằng `oha`
```bash
bash deploy/loadtest/oha_quick.sh
```
Biến môi trường tùy chọn:
- `TARGET_URL` (mặc định: `http://127.0.0.1:3000`)
- `OHA_DURATION` (mặc định: `10s`)
- `OHA_CONCURRENCY` (mặc định: `10`)

## 2. Kịch bản nhiều bước bằng `k6`
```bash
k6 run deploy/loadtest/k6_staging_flows.js
```
Biến môi trường tùy chọn:
- `BASE_URL` (mặc định: `http://127.0.0.1:3000`)
- `LOADTEST_USER` (mặc định: `LABA-ADM` — tài khoản seed giả)
- `LOADTEST_PASSWORD` (mặc định: `VietqoraDemo#2026` — mật khẩu seed giả local)
- `ALLOW_STAGING_LOADTEST=1` (bắt buộc chỉ khi trỏ tới URL staging không phải localhost; production vẫn bị chặn).
