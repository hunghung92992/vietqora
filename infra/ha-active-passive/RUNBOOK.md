# RUNBOOK VẬN HÀNH KHẨN CẤP — VIETQORA HA (ACTIVE-PASSIVE)

> **Nguyên tắc vàng chống Split-Brain:** Tại MỌI thời điểm, chỉ duy nhất **01** máy chủ được phép có PostgreSQL ở chế độ Read/Write và nhận lưu lượng Cloudflare.

---

## 1. Khi nhận cảnh báo VPS 1 sập (`Failover -> VPS 2`)

### Bước 1 — Xác nhận VPS 1 thực sự ngừng hoạt động (30 giây)
1. Kiểm tra `https://vietqora.io.vn/health` từ trình duyệt hoặc terminal.
2. Thử SSH vào VPS 1 (`ssh -p 23765 root@140.245.52.38`):
   - Nếu VPS 1 chỉ chết container `vietqora-api`/`nginx` mà DB vẫn sống → khởi động lại dịch vụ trên VPS 1 nhanh hơn là failover.
   - Nếu VPS 1 mất kết nối hoàn toàn, treo phần cứng, hoặc hỏng đĩa → **chuyển ngay sang Bước 2**.
   - Nếu VPS 1 vẫn còn SSH được nhưng bạn chủ động muốn chuyển sang VPS 2 (bảo trì / diễn tập) → **BẮT BUỘC tắt toàn bộ container trên VPS 1 trước**:
     ```bash
     cd /opt/vietqora && docker compose -f deploy/docker-compose.tunnel.yml \
       -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
       --env-file deploy/.env.prod down
     ```

### Bước 2 — Chạy kịch bản Failover trên VPS 2 (60 giây)
SSH vào VPS 2 (`ssh -p 26044 root@193.122.243.16`):
```bash
cd /opt/vietqora/infra/ha-active-passive
bash failover-to-vps2.sh
# (Chỉ thêm --force nếu bạn đã tự tay dừng toàn bộ VPS 1 ở Bước 1)
```
Script sẽ tự động:
1. Kiểm tra chéo xác nhận VPS 1 không còn phản hồi (tránh Split-Brain).
2. Chạy `SELECT pg_promote(true, 60);` nâng PostgreSQL VPS 2 lên Read/Write.
3. Khởi động toàn bộ dịch vụ (`--profile active`: `gotrue`, `vietqora-api`, `web`, `nginx`, `cloudflared` Tunnel #2).
4. Kiểm tra `http://127.0.0.1:8080/health` và giao dịch ghi thử vào PostgreSQL.
5. Tự động cập nhật 2 bản ghi CNAME (`vietqora.io.vn`, `s3.vietqora.io.vn`) sang Tunnel #2 trên Cloudflare (hoặc in hướng dẫn bấm tay 30 giây nếu chưa điền `CF_API_TOKEN`).

### Bước 3 — Xác nhận sau Failover
- Mở `https://vietqora.io.vn/login`, đăng nhập và tạo 1 bản ghi thử (hoặc kiểm tra ảnh tiêu bản `/slides` trên `https://s3.vietqora.io.vn`).
- Kiểm tra `sync-minio.sh` đã tự bỏ qua đồng bộ chiều cũ (nhờ kiểm tra `pg_is_in_recovery() == t`).

---

## 2. Khi VPS 1 sống lại (`Failback an toàn`)

> **CẢNH BÁO ĐỎ:** Khi VPS 1 khởi động lại sau sự cố, Docker (`restart: unless-stopped`) có thể tự bật lại container cũ!
> **TUYỆT ĐỐI KHÔNG** trỏ DNS ngược về VPS 1 khi chưa đồng bộ dữ liệu mới từ VPS 2 về VPS 1!

Xem quy trình chi tiết từng lệnh trong [`failback-guide.md`](failback-guide.md) và dùng trợ thủ [`failback-to-vps1.sh`](failback-to-vps1.sh).

---

## 3. Giám sát bổ sung (UptimeRobot — 0đ)

Ngoài `healthcheck-alert.sh` chạy mỗi 2 phút trên VPS 2 (gửi cảnh báo Telegram), nên tạo thêm 1 monitor miễn phí trên **UptimeRobot** (kiểm tra từ bên ngoài Internet để phát hiện cả trường hợp VPS 2 cũng mất mạng):
- **Monitor Type:** HTTP(s) Keyword / Status
- **URL:** `https://vietqora.io.vn/health`
- **Interval:** 5 phút
- **Alert Contacts:** Email quản trị + Telegram Webhook

---

## 4. Checklist Nghiệm thu & Diễn tập thực tế (Giai đoạn 6)

- [ ] **Kiểm tra 1 — Mạng VPN & Tường lửa:** `bash check-ha-status.sh` báo ping VPN 2 chiều `< 50ms` và cổng `5432` trên cả `140.245.52.38` và `193.122.243.16` đều bị chặn từ Internet.
- [ ] **Kiểm tra 2 — Đồng bộ DB dưới 2 giây:** Tạo/sửa 1 bản ghi thử trên VPS 1 (hoặc chèn dòng vào bảng kiểm thử) → truy vấn `SELECT` trên PostgreSQL VPS 2 thấy xuất hiện trong `< 2 giây`, `replay_lag_bytes = 0`.
- [ ] **Kiểm tra 3 — Đồng bộ tệp MinIO S3:** Tải 1 tệp ảnh/PDF lên VPS 1 → sau tối đa 60 giây (hoặc chạy `sync-minio.sh`), tệp xuất hiện đầy đủ trong bucket `vietqora-evidence` trên VPS 2.
- [ ] **Kiểm tra 4 — Backup Standby:** Chạy thử `bash standby-backup.sh` trên VPS 2 → sinh tệp `.dump.enc` + `.sha256` trong `/var/backups/vietqora-standby` mà không làm tăng tải VPS 1.
- [ ] **Kiểm tra 5 — Diễn tập Failover & Failback:** Dừng toàn bộ stack VPS 1 → chạy `failover-to-vps2.sh --force` trên VPS 2 → đăng nhập `https://vietqora.io.vn`, tạo dữ liệu mới thành công → chạy quy trình `failback-guide.md` đưa dữ liệu mới ngược về VPS 1 không mất 1 byte nào.
