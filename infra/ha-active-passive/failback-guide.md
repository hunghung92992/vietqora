# HƯỚNG DẪN FAILBACK AN TOÀN (VPS 2 ACTIVE -> TRẢ LẠI VPS 1 PRIMARY)

Tài liệu này dùng **SAU KHI** đã Failover sang VPS 2 và VPS 1 vừa hoạt động trở lại.
Mục tiêu tuyệt đối: **Không mất bất kỳ dữ liệu nào người dùng đã ghi trên VPS 2 trong thời gian VPS 1 chết, và không bao giờ để 2 Primary chạy song song.**

---

## Tóm tắt 5 bước bắt buộc (không được đảo thứ tự)

### Bước 1 — Cô lập ngay VPS 1 khi vừa lên lại
SSH vào VPS 1 và dừng toàn bộ container ứng dụng + tunnel để ngăn mọi ghi nhầm:
```bash
cd /opt/vietqora
docker compose -f deploy/docker-compose.tunnel.yml \
  -f infra/ha-active-passive/compose/docker-compose.ha-primary.yml \
  --env-file deploy/.env.prod down
```

### Bước 2 — Mở quyền Replication trên VPS 2 (đang là Primary tạm thời)
Đảm bảo VPS 2 có user `replicator`, `pg_hba.ha.conf` cho phép VPS 1 kết nối qua VPN và tạo slot `vietqora_vps1_failback_slot`. *(Script `failback-to-vps1.sh step2-prepare-vps2` thực hiện tự động bước này.)*

### Bước 3 — Đồng bộ ngược dữ liệu mới nhất từ VPS 2 -> VPS 1
1. **Đồng bộ PostgreSQL (VPS 2 -> VPS 1):**
   - Dùng `pg_basebackup -R` (an toàn tuyệt đối 100%, chỉ mất vài giây với DB `< 500 MB`) hoặc `pg_rewind` (nếu DB lớn hàng chục GB — đã bật sẵn `wal_log_hints = on`).
   - Khởi động PostgreSQL trên VPS 1 ở chế độ **Hot Standby** bám theo VPS 2 và chờ `replay_lag_bytes = 0`.
2. **Đồng bộ tệp MinIO S3 (chiều ngược VPS 2 -> VPS 1):**
   - Chạy `rclone sync vps2_minio:vietqora-evidence vps1_minio:vietqora-evidence` qua VPN để kéo toàn bộ ảnh/PDF mới tải lên trong thời gian chạy trên VPS 2 về VPS 1.

### Bước 4 — Chuyển giao quyền ghi không mất dữ liệu (Switchover trong ~15 giây)
1. Tắt nhận khách trên VPS 2 (`docker compose ... stop cloudflared nginx vietqora-api gotrue`).
2. Chạy đồng bộ MinIO lần cuối `VPS 2 -> VPS 1` để vét nốt file vừa tải lên.
3. Xác nhận `pg_wal_lsn_diff(sent_lsn, replay_lsn) = 0` giữa VPS 2 và VPS 1, sau đó dừng `vietqora-postgres` trên VPS 2.
4. Promote PostgreSQL trên VPS 1 lên Primary Read/Write (`SELECT pg_promote(true, 60);`).
5. Bật lại toàn bộ stack `ha-primary` trên VPS 1 (`web`, `vietqora-api`, `gotrue`, `nginx`, `cloudflared` Tunnel #1) và kiểm tra `/health`.
6. Đổi 2 bản ghi CNAME trên Cloudflare (`vietqora.io.vn`, `s3.vietqora.io.vn`) quay về **Tunnel #1**.

### Bước 5 — Đưa VPS 2 trở về Hot Standby bám theo VPS 1
Chạy lại:
```bash
cd /opt/vietqora/infra/ha-active-passive
bash setup-replication.sh
bash check-ha-status.sh
```
Xác nhận `VPS 1: is_standby = f`, `VPS 2: is_standby = t`, `state = streaming`, `replay_lag_bytes = 0`.
