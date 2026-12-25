# VIETQORA v3.0-RS — Go-Live Runbook

Tài liệu này là kế hoạch vận hành thực tế cho đội triển khai. Không điền secrets vào tài liệu, chat, ticket hoặc shell history. Mọi giá trị trong `<...>` phải được thay bằng giá trị quản trị viên tạo trong secret manager.

## 0. Quy tắc an toàn và điều kiện trước khi bắt đầu

- Dùng repository/tag đã được phê duyệt; giữ bản backup của database và object storage trước mỗi lần thay đổi.
- Không dùng `supabase/seed.sql` cho production.
- Không chạy reset trên production. `supabase db reset` chỉ được phép trên database disposable.
- Secrets phải đi qua secret manager hoặc file `deploy/.env.prod` quyền `600`; không commit file này.
- Chỉ mở firewall TCP `22`, `80`, `443`. Grafana/Prometheus/Alertmanager chỉ truy cập qua SSH tunnel/VPN.
- Pilot chỉ dùng dữ liệu giả/đã khử định danh; không đưa PII bệnh nhân vào hệ thống.

## 1. Chọn phương án hạ tầng

### Phương án A — 1 VPS tự chủ (`docker-compose.prod.yml`)

**Dùng khi:** cần toàn quyền vận hành PostgreSQL/GoTrue/MinIO, có đội quản trị backup và chịu trách nhiệm HA/restore.

**Sizing tối thiểu cho Pilot:**

- 4 vCPU, RAM 8 GB, SSD NVMe 160 GB trở lên.
- Khuyến nghị Production nhỏ: 8 vCPU, RAM 16 GB, SSD NVMe 300 GB trở lên, disk monitoring riêng hoặc volume riêng.
- Dành dung lượng cho PostgreSQL, object storage, backup cục bộ tạm thời, logs và tối thiểu 30% headroom.
- Có snapshot/VPS backup độc lập; không coi volume cùng VPS là off-site backup.

**Ưu điểm:** dữ liệu DB/Auth/S3 nằm trong vùng kiểm soát; latency nội bộ thấp.

**Chi phí/rủi ro:** tự vận hành Postgres, GoTrue, MinIO, nâng cấp, replication, restore và disk failure.

**Checklist chọn A:**

- [ ] Có lịch backup PostgreSQL + S3 và bản sao off-site.
- [ ] Có người on-call xử lý disk/DB/MinIO.
- [ ] Có diễn tập restore trước Pilot.
- [ ] Có TLS certificate và DNS cho `app.<domain>` và `s3.<domain>`.
- [ ] Có policy retention, encryption-at-rest và access control.

### Phương án B — Cloud-managed (`docker-compose.cloud.yml` + Supabase Cloud/R2/S3)

**Dùng khi:** ưu tiên giảm vận hành DB/Auth/S3 và có nhà cung cấp cloud được phê duyệt.

**Sizing tối thiểu cho app VPS:**

- 2–4 vCPU, RAM 4–8 GB, SSD 80 GB cho image/cache/log tạm; tăng theo số người dùng và worker.
- DB/Auth/S3 sizing, backup và retention theo SLA nhà cung cấp; bật region/backup phù hợp yêu cầu dữ liệu.

**Ưu điểm:** giảm tải quản trị DB/Auth/storage, có managed backup/monitoring theo gói.

**Chi phí/rủi ro:** phụ thuộc nhà cung cấp, egress/cost, network policy, data residency và outage bên ngoài.

**Checklist chọn B:**

- [ ] Đã xác nhận SLA, region, retention và quyền export dữ liệu.
- [ ] Đã tạo database bucket riêng tư; không public bucket.
- [ ] `S3_PUBLIC_ENDPOINT` là HTTPS thật cho presigned browser URLs.
- [ ] CORS chỉ cho `https://app.<domain>` và origin được phê duyệt.
- [ ] Đã kiểm tra service account/JWT/JWKS và rotation procedure.

### DNS, firewall và TLS chung

- [ ] `app.<domain>` trỏ về public IP/load balancer của Nginx.
- [ ] `s3.<domain>` trỏ cùng gateway nếu self-host MinIO; nếu R2/S3 managed thì dùng endpoint theo provider.
- [ ] UFW: allow `22/tcp` từ bastion/VPN được duyệt; allow `80/tcp`, `443/tcp`; deny mọi port khác.
- [ ] Không expose `5432`, `9000`, `9001`, `9999`, `9090`, `9093`, `3001` ra Internet.
- [ ] Cài `fullchain.pem` và `privkey.pem` vào `deploy/nginx/certs/` với owner/mode tối thiểu cần thiết.
- [ ] Certbot hoặc Cloudflare Origin CA có lịch gia hạn; sau gia hạn chạy `nginx -t` rồi reload.
- [ ] Kiểm tra TLS 1.2/1.3, HSTS, CSP, redirect HTTP→HTTPS và S3 SigV4 Host preservation.

## 2. Ngày 0 — T-0 Launch Sequence

### T-0.1 — Chuẩn bị secrets

Sinh secrets bằng secret manager hoặc công cụ hệ điều hành phù hợp; không paste giá trị vào chat. Tối thiểu cần:

- `TOTP_ENC_KEY` — khóa ngẫu nhiên mạnh, tối thiểu 32 ký tự theo script; khuyến nghị 32 bytes random dạng hex.
- `BACKUP_ENC_KEY` — khóa ngẫu nhiên mạnh, lưu tách khỏi backup archive.
- `GOTRUE_JWT_SECRET` — secret dài, random, không tái sử dụng.
- `POSTGRES_PASSWORD` — random, unique.
- `S3_ACCESS_KEY`, `S3_SECRET_KEY` — service credentials giới hạn bucket.
- `GRAFANA_ADMIN_PASSWORD` — random, đổi sau onboarding nếu policy yêu cầu.
- `TELEGRAM_BOT_TOKEN`, `TELEGRAM_CHAT_ID` nếu bật cảnh báo Telegram.
- `PUBLIC_APP_URL`, `S3_PUBLIC_ENDPOINT`, `CORS_ALLOWED_ORIGINS`, `TRUSTED_PROXY_IPS`.

Thực hiện:

1. Copy `deploy/.env.prod.example` thành `deploy/.env.prod` trên host triển khai.
2. Điền secrets bằng secret manager/secure editor; không in file.
3. `chmod 600 deploy/.env.prod` và xác nhận owner là account triển khai.
4. Kiểm tra file tồn tại bằng `test -f`, không dùng `cat`, `printenv` hoặc `grep` để in secrets.
5. Kiểm tra Compose interpolate bằng `docker compose ... config --quiet`; xử lý lỗi required variable.

### T-0.2 — TLS và gateway

1. Cài certificate cho `app.<domain>` và `s3.<domain>` nếu self-host S3.
2. Xác nhận Nginx config mount certificates read-only.
3. Chạy `docker compose ... config --quiet`.
4. Sau khi stack chạy, chạy `nginx -t` trong container và kiểm tra:
   - HTTP thường redirect 301 sang HTTPS.
   - `/health` trả healthy nhưng không lộ metrics.
   - `/api/v1/events/stream` và assistant SSE có `proxy_buffering off`.
   - archive upload đúng giới hạn 12 MiB.
   - S3 proxy giữ nguyên `Host` cho AWS SigV4.

### T-0.3 — Khởi động stack

Phương án A:

```bash
docker compose -f deploy/docker-compose.prod.yml --env-file deploy/.env.prod up -d --build
```

Phương án B:

```bash
docker compose -f deploy/docker-compose.cloud.yml --env-file deploy/.env.prod up -d --build
```

Sau đó:

1. `docker compose ... ps` — mọi service phải healthy hoặc trạng thái được giải thích.
2. Xem logs có chọn lọc, không dump env/secrets.
3. Chạy `deploy/scripts/init_prod.sh` với `ENV_FILE` trỏ vào file secret trên host.
4. Script phải áp dụng migrations M00–M36, không seed demo, kiểm tra FORCE RLS và tạo/kiểm tra bucket private.
5. Lưu output không chứa secrets vào release evidence.
6. Xác nhận database migration version và số bảng/RLS bằng query read-only được phê duyệt; không tuyên bố PASS nếu chưa có kết quả runtime.

### T-0.4 — Tạo Super Admin và Lab pilot

1. Tạo tài khoản đầu tiên qua GoTrue Admin API hoặc flow quản trị đã phê duyệt; không ghi password/token vào log.
2. Đăng nhập bằng HTTPS.
3. Bật TOTP 2FA bắt buộc; lưu recovery material offline theo policy.
4. Tạo Lab pilot ở trạng thái chờ duyệt, sau đó Super duyệt sang Active.
5. Tạo các tài khoản thử nghiệm tách biệt cho `LAB_ADMIN`, `LAB_STAFF`, `VIEWER`.
6. Gán scoped permissions tối thiểu; không cấp export/raw/financial flag mặc định.
7. Xác nhận soft lock/disable account thu hồi quyền mà không phá audit history.

### T-0.5 — Smoke test HTTPS 10 điểm

Ghi lại timestamp, role, endpoint/UI, status và kết quả; không lưu token hoặc dữ liệu nhạy cảm.

1. Login bằng email và employee code; lỗi login không tiết lộ tài khoản tồn tại.
2. TOTP challenge/verify và auto-lock/unlock.
3. Dashboard summary và SSE alert stream.
4. Upload presign→PUT→commit một file fake; SHA-256 đúng; bucket vẫn private.
5. Xem ảnh logo/evidence qua `S3_PUBLIC_ENDPOINT` HTTPS.
6. Tạo IQC fake data, kiểm tra Westgard/Hard-Lock và quyền unlock.
7. Kiểm tra calendar/alert 6 nguồn và escalation fake.
8. Kiểm tra 20 page permissions: VIEWER không thể EDIT/approve/upload; backend trả 403.
9. Knowledge Portal đọc được; Content Studio chỉ mở đúng role/scope.
10. Assistant AI flow dùng provider test/mock, không gửi PII, không lộ upstream secret; kiểm tra audit trail.

**Abort:** dừng Pilot nếu bất kỳ test nào có cross-tenant data, presigned URL public ngoài policy, PII, bypass 403, audit mutation, TLS/CSP lỗi hoặc service restart loop.

## 3. Pilot 1–2 tuần — một Phòng Xét nghiệm

### Vận hành song song

- Ngày 1–3: chạy song song sổ giấy + hệ thống; chỉ fake/non-production hoặc dữ liệu đã khử định danh cho dry-run.
- Ngày 4–7: cho phép workflow nghiệp vụ giới hạn, QA đối chiếu mỗi ngày với sổ giấy.
- Tuần 2: chạy đầy đủ các ca được duyệt; ghi incident, latency, failed login, alert SLA, backup và restore evidence.
- Không mở thêm Lab khi chưa hoàn thành exit criteria.

### Đào tạo theo nhóm

**LAB_ADMIN/QA**

- Onboarding Lab, nhân sự, RBAC/7 flags/scopes.
- TOTP, auto-lock, hard-lock/unlock có lý do.
- IQC/EQA/CAPA, evidence upload/commit, audit verification.
- Backup/restore request và incident escalation.

**LAB_STAFF**

- Dashboard việc trong ca, nhập IQC, cảnh báo, calendar/hand-over.
- LIS sandbox và Zero-PII: tuyệt đối không nhập tên/CCCD/ngày sinh/PID.
- Kiểm tra quyền read-only và quy trình báo sự cố.

**VIEWER/đoàn kiểm tra**

- Inspector/read-only view, search, SOP/knowledge, acknowledgement.
- Không upload, sửa, duyệt, export raw hoặc xem finance nếu không có flag.

### Tiêu chí kết thúc Pilot

- [ ] 100% smoke test pass và không có incident Critical/High mở.
- [ ] Không có PII hoặc cross-tenant leak trong log/evidence review.
- [ ] Login lockout, TOTP, RBAC/scoped permissions đã được QA ký.
- [ ] Backup chạy theo lịch và restore sample thành công.
- [ ] Alerts có owner, SLA và escalation record.
- [ ] Người dùng hoàn tất đào tạo; có attendance và competency sign-off.
- [ ] DB/RLS/pgTAP, E2E và frontend build gates xanh.
- [ ] Product owner + QA + SRE ký quyết định mở rộng.

### Edge Bridge riêng

1. Cài `vietqora-edge-bridge` trên máy PXN tách biệt, service account không có quyền admin dư thừa.
2. Chạy `NONE`/sandbox hoặc `vietqora-lis-sim` trước; không kết nối máy thật ở bước đầu.
3. Cấp device token riêng theo máy; đặt expiry/rotation/revoke procedure.
4. Gửi bản tin fake ASTM/HL7/ASCII có PID để xác nhận scrubber loại bỏ 100% PII.
5. Kiểm tra offline SQLite WAL, retry, dedup, archive report và không mất bản tin.
6. Sau QA sign-off mới chuyển profile sang máy thật; ghi mapping/protocol version và rollback profile.
7. Khi sự cố, disable token/profile trước, giữ black-box evidence, không xóa log.

## 4. Day-2 Operations

### Monitoring

1. Khởi động monitoring compose sau khi network `vietqora_edge` tồn tại:

```bash
docker compose -f deploy/docker-compose.monitoring.yml --env-file deploy/.env.prod up -d
```

2. Xác nhận Prometheus, Alertmanager, Loki, Promtail, Grafana healthy.
3. Truy cập UI qua SSH tunnel, ví dụ bind local của quản trị viên; không mở port monitor ra Internet.
4. Cấu hình Telegram token/chat ID qua secret manager/env file; gửi test alert và xác nhận không lộ token.
5. Theo dõi tối thiểu: service health, API 5xx/latency, DB disk/connection, S3 capacity, worker queue, backup age, TLS expiry, failed login/lockout, hard-lock/alert SLA.
6. Đặt retention và giới hạn log; rà PII trong log định kỳ.

### Backup

1. Cài cron bằng `deploy/scripts/install_backup_cron.sh` sau khi review path và account.
2. Chạy backup thủ công lần đầu trên fake/staging hoặc cửa sổ được phê duyệt.
3. Xác nhận archive `.tar.gz.enc` tạo thành công, SHA-256 lưu riêng, quyền file hạn chế.
4. Đồng bộ bản mã hóa off-site sang bucket/host khác region nếu policy yêu cầu; không xóa bản local trước khi xác nhận remote.
5. Giữ retention tối thiểu theo policy: 30 ngày vận hành, 12 tháng báo cáo, 5 năm hồ sơ bắt buộc nếu áp dụng.
6. Chạy `restore_drill.sh` hàng tháng trên host/database disposable, không overwrite production trực tiếp.
7. Ghi lại thời gian restore, checksum, migration version, object count và kết quả login/read-only smoke.

### Incident severity

- **SEV-1:** PII leak, cross-tenant access, auth bypass, audit tampering, DB corruption, S3 public exposure. Cô lập ngay, revoke tokens/keys, chuyển read-only hoặc tắt gateway, bảo toàn evidence, thông báo incident owner.
- **SEV-2:** API unavailable, worker/alerts hỏng, backup fail, TLS sắp hết hạn, repeated 5xx. Giảm blast radius, mở incident, khôi phục trong maintenance window.
- **SEV-3:** UI lỗi, report format, non-critical performance. Tạo ticket, workaround, đưa vào release kế tiếp.

## 5. Rollback Plan

### Rollback phiên bản ứng dụng

1. Freeze deploy và thông báo incident channel.
2. Giữ logs/metrics và ghi version/container digest hiện tại.
3. Xác định image/tag cuối cùng đã smoke pass.
4. `docker compose` pull/run tag cũ; không xóa volume.
5. Kiểm tra `/health`, HTTPS, login test account, dashboard, read-only viewer và SSE.
6. Nếu app cũ không tương thích DB migration mới, **không tự rollback schema**; chuyển sang DB restore/forward fix theo owner.
7. Ghi nguyên nhân, diff cấu hình và quyết định mở lại traffic.

### Rollback khi DB lỗi

1. Dừng write traffic hoặc bật maintenance/read-only.
2. Xác định last known good backup và verify checksum.
3. Clone restore vào database disposable trước.
4. Chạy schema/version checks, RLS/pgTAP phù hợp, application smoke.
5. Phê duyệt cutover; giữ database lỗi ở trạng thái forensic, không xóa.
6. Cập nhật connection target/secret nếu cutover; restart API/worker theo thứ tự.
7. Chạy 10 smoke tests, theo dõi metrics và thông báo kết quả.

### Xoay vòng secret

1. Mở change/incident, xác định secret bị lộ và blast radius.
2. Sinh secret mới trong secret manager; không gửi qua chat.
3. Nếu provider hỗ trợ overlap, triển khai secret mới trước rồi revoke secret cũ sau smoke; nếu không, maintenance window.
4. Rotate JWT/GoTrue, DB, S3, TOTP encryption, backup encryption, Telegram/Grafana theo thứ tự phụ thuộc.
5. Revoke sessions/device tokens nếu cần; buộc user reset TOTP/password khi policy yêu cầu.
6. Kiểm tra presigned URLs cũ, backup decrypt/restore và audit log.
7. Cập nhật secret inventory/expiry; xóa secret cũ khỏi mọi host/log/cache.

## 6. Release evidence checklist

- [ ] Git commit/tag đã được product owner phê duyệt; working tree không có thay đổi ngoài release manifest.
- [ ] `cargo fmt`, `cargo clippy`, `cargo nextest`, doctests pass.
- [ ] `cargo audit`/`cargo deny` có owner cho mọi warning/exception.
- [ ] Frontend typecheck/unit/build pass và artifact hash được lưu.
- [ ] DB reset/pgTAP trên môi trường disposable pass; runtime RLS count và revoke evidence lưu.
- [ ] Compose syntax, image scan, TLS/CSP, firewall review pass.
- [ ] Playwright desktop/mobile cho LAB_ADMIN/LAB_STAFF/VIEWER pass.
- [ ] Smoke test HTTPS 10 điểm pass.
- [ ] Backup + restore drill pass.
- [ ] Monitoring/Telegram alert test pass.
- [ ] Pilot exit criteria được QA/SRE/Product ký.

**Chỉ sau khi toàn bộ checklist trên đạt mới chuyển quyết định từ NO-GO sang GO Pilot/Production.**
