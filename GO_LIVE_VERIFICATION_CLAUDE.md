# VIETQORA v3.0-RS — Go-Live Verification (Claude)

- **Phạm vi:** kiểm định phát hành chỉ đọc trên nhánh `feat/v3-rs-architecture` tại repository local.
- **Nguyên tắc:** không đọc/in `.env` hoặc khóa bí mật; không sửa mã nguồn ứng dụng/migration; không commit/push/tag; không chạy `supabase db reset` phá dữ liệu thử nghiệm.
- **Bằng chứng:** các lệnh trong tài liệu này đã chạy trong phiên kiểm định hiện tại. Kết quả lịch sử trong `AUDIT_COMPREHENSIVE_CLAUDE.md` chỉ được dùng để đối chiếu, không thay thế bằng chứng mới.
- **Kết luận:** **NO-GO** cho Production. Có thể chuẩn bị Pilot sau khi đóng các điều kiện tiên quyết ở §5.

## 1. Snapshot kiểm định

### Git

- Branch: `feat/v3-rs-architecture`.
- HEAD kiểm định: `95fdf58 chore(deploy,security): harden Go-Live stack (CIDR proxy, S3 public endpoint, TLS/CSP, GoTrue, monitoring) and stabilize 404/404 tests`.
- Working tree đã có nhiều thay đổi chưa commit và nhiều tệp untracked từ trước phiên. Không có thao tác commit/push/tag trong phiên.
- Các tài liệu đầu ra này là tài liệu kiểm định mới; không xem working tree là sạch.

### Lệnh đã chạy và trạng thái

| Cổng | Trạng thái | Bằng chứng phiên này |
|---|---|---|
| `cargo fmt --all -- --check` | **PASS** | Exit 0, không có output. |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | `Finished dev profile`, exit 0. |
| `RUST_TEST_THREADS=1 cargo nextest run --workspace --test-threads=1 --no-fail-fast` | **PASS** | `404 tests run: 404 passed, 0 skipped`; exit 0. |
| `cargo test --workspace --doc` | **PASS** | Tất cả doctest workspace kết thúc `ok`, exit 0. |
| `cargo audit` | **WARN** | Không có CVE được báo; cảnh báo `chrono 0.4.45` unmaintained (`RUSTSEC-2026-0543`) và các crate yanked `pin-project-lite`, `serde`, `serde_core`, `serde_derive`; công cụ báo `5 allowed warnings`. |
| `cargo deny check` | **PASS/WARN** | `advisories ok, bans ok, licenses ok, sources ok`; còn duplicate versions của `base64`, `bitflags`, `getrandom`, `hashbrown`, `hashlink`, `nix`, `syn`, `tower-http`, `windows-sys`. |
| `npm --prefix web run typecheck` | **PASS** | `tsc --noEmit` exit 0. |
| `npm --prefix web run test:unit` | **PASS** | `37 tests`, `37 pass`, `0 fail`, `0 skipped`. |
| `npm --prefix web run build` | **BLOCKED** | `vite build` dừng vì thiếu `@rollup/rollup-linux-x64-gnu` trong `node_modules`; không xóa `node_modules`/lockfile trong phiên. |
| Deployment shell syntax + Compose config | **PASS** | `bash -n` cho 4 script và 3 lệnh `docker compose ... config --quiet` exit 0. |
| Docker daemon | **PASS** | `docker info` exit 0; Docker Desktop daemon phản hồi. |
| API local `/health` | **BLOCKED** | `curl http://127.0.0.1:3000/health` connection refused; không có API local đang chạy. |
| Supabase local status | **PARTIAL/BLOCKED** | Docker/Supabase CLI có phản hồi status, nhưng không chạy reset hoặc pgTAP theo giới hạn an toàn; status output có chứa local development credentials nên không được chép vào tài liệu. |
| `supabase db reset` + pgTAP | **BLOCKED / NOT RUN** | Bị loại khỏi phiên theo yêu cầu không phá dữ liệu thử nghiệm; chưa có bằng chứng runtime cho RLS/schema. |
| Playwright E2E Desktop/Mobile | **BLOCKED** | API/frontend runtime chưa khởi động; không chạy để tránh kết quả suy diễn. |
| `oha`/`k6` | **BLOCKED** | Không có API local; không chạy tải trên target ngoài phạm vi. |

## 2. Đối chiếu các lỗi và phát hiện từ audit trước

| Phát hiện lịch sử | Trạng thái hiện tại | Bằng chứng / ghi chú |
|---|---|---|
| 7 lỗi nextest trong `mod_ai_assistant`, `mod_ai_im_bridge`, `mod_page_permissions` | **ĐÃ ĐÓNG theo kiểm định test** | Lần chạy mới nhất là 404/404 pass. Không còn được coi là blocker test; không xóa hoặc nới test. |
| Promtail mount `/var/run/docker.sock` | **ĐÃ ĐÓNG ở cấu hình hiện tại** | `deploy/docker-compose.monitoring.yml` không mount socket; chỉ mount `/var/lib/docker/containers` read-only. |
| Monitoring thiếu `user`, resource limits, healthchecks | **ĐÃ ĐÓNG ở cấu hình hiện tại** | Các service hiện có `user`, `mem_limit`, `cpus`, `pids_limit`, `healthcheck` theo static review. |
| API/worker `env_file required: false` | **ĐÃ ĐÓNG ở cấu hình hiện tại** | Compose production/cloud dùng `required: true`. |
| Production chỉ publish HTTP | **ĐÃ ĐÓNG ở cấu hình hiện tại** | Compose publish 80/443; Nginx redirect 80→443 và listen TLS 1.2/1.3. |
| Frontend build thiếu Rollup native package | **CÒN MỞ** | Lệnh build mới nhất vẫn fail với `Cannot find module @rollup/rollup-linux-x64-gnu`. |
| Docker/Supabase/pgTAP chưa xác nhận | **CÒN MỞ** | Docker daemon hiện phản hồi, nhưng không chạy reset/pgTAP theo giới hạn an toàn; cần một cửa sổ kiểm định DB được phê duyệt. |
| API runtime/E2E/load chưa đo | **CÒN MỞ** | API health connection refused; runtime chưa được khởi động. |
| Coverage tổng thấp trong audit trước | **CÒN MỞ / CHƯA ĐO LẠI** | Phiên này không chạy `cargo llvm-cov`; chưa dùng coverage làm điều kiện PASS. |

## 3. Kiểm định cấu hình Go-Live

### 3.1 Compose và monitoring

Đã chạy thành công:

```text
bash -n deploy/scripts/init_prod.sh
bash -n deploy/scripts/install_backup_cron.sh
bash -n deploy/scripts/backup.sh
bash -n deploy/scripts/restore_drill.sh
docker compose -f deploy/docker-compose.prod.yml ... config --quiet
docker compose -f deploy/docker-compose.cloud.yml ... config --quiet
docker compose -f deploy/docker-compose.monitoring.yml ... config --quiet
```

Static review xác nhận:

- Monitoring UI bind `127.0.0.1` cho Prometheus, Alertmanager và Grafana.
- Promtail không mount Docker daemon socket; log container mount read-only.
- Monitoring services có non-root `user`, resource limits và healthcheck.
- Production API/worker env file là `required: true`.
- Postgres, GoTrue và MinIO chỉ ở `backend` network `internal: true`; không có host port publish cho DB/Storage.
- Nginx có redirect 80→443, TLS 1.2/1.3, HSTS, CSP, SSE buffering off, archive endpoint 12 MiB và S3 proxy giữ `Host`/URI cho SigV4.
- `init_prod.sh` chỉ duyệt `supabase/migrations/*.sql`, không nạp `supabase/seed.sql`, có kiểm tra độ dài `TOTP_ENC_KEY`/`BACKUP_ENC_KEY`.

### 3.2 Static RLS/schema

Migration inventory hiện có các file từ M00 tới M36, với một số migration timestamp bổ sung/hardening. Static grep cho `ENABLE/FORCE ROW LEVEL SECURITY` chỉ tạo ra số đếm theo file chứa text, không đủ chứng minh số bảng runtime. Vì vậy:

- **Không tuyên bố 96 bảng FORCE RLS đã PASS.**
- Cần chạy `supabase db reset` trên database disposable/được phê duyệt và `supabase test db`/pgTAP để xác nhận schema, RLS, revoke và search path.
- `init_prod.sh` có query kiểm tra `relrowsecurity` + `relforcerowsecurity`, nhưng chưa được chạy trên production-like database trong phiên này.

### 3.3 Runtime panic scan

Scan các đường dẫn được yêu cầu không phát hiện `.unwrap()`/`.expect()`/`panic!()` trong các file Go-Live auth/IQC được nêu trước đó, ngoại trừ các `expect` trong `crates/vietqora-api/src/routes/eqa/export/docx.rs` (parser/helper và test). Các điểm này cần review riêng nếu parser có thể nhận input không tin cậy; chưa ghi nhận exploit từ scan chữ nghĩa.

## 4. Rủi ro còn mở

### High — chặn Go-Live

1. **Không có bằng chứng runtime DB/RLS/pgTAP.**
   - Tác động: chưa chứng minh 100% bảng bắt buộc FORCE RLS, cross-tenant isolation, revoke quyền trực tiếp và Zero-PII checks trên PostgreSQL thực.
   - Điều kiện đóng: chạy trên DB disposable hoặc môi trường được phê duyệt, lưu kết quả pgTAP và test reset; không dùng production data.

2. **Frontend production bundle chưa build được.**
   - Tác động: chưa có artifact SPA để triển khai.
   - Lỗi cụ thể: thiếu `@rollup/rollup-linux-x64-gnu` trong `web/node_modules`.
   - Điều kiện đóng: khôi phục dependency trong workspace disposable/đúng OS theo quy trình của team, không xóa lockfile mù quáng; chạy lại typecheck, unit, build.

### Medium — chặn Pilot/Production evidence

3. **API health/runtime smoke chưa chạy.**
   - `127.0.0.1:3000/health` connection refused.
   - Cần khởi động stack local/staging giả lập, chạy HTTPS smoke test, ghi response status và không ghi token/secret.

4. **Playwright E2E desktop/mobile chưa chạy.**
   - Cần chạy sau khi API + web runtime sẵn sàng ở 1440×900 và 375×812, với LAB_ADMIN/LAB_STAFF/VIEWER; kiểm tra console/pageerror/network/overflow/RBAC.

5. **Cargo audit warning.**
   - `chrono` unmaintained không có fixed upgrade trong advisory hiện tại; crate yanked vẫn xuất hiện trong lock graph.
   - Không phải CVE đã báo, nhưng cần owner chấp nhận rủi ro hoặc kế hoạch thay thế/pin hợp lệ trước Production.

6. **Duplicate dependency versions.**
   - `cargo deny` pass policy nhưng còn duplicate versions. Giảm duplicates khi không làm thay đổi hành vi; ghi nhận exception nếu không thể hợp nhất.

### Low — sau khi blocker đóng

7. Chạy lại coverage và ưu tiên reports/export/import, XML/ZIP, backup/restore, worker notification paths.
8. Chạy `oha`/`k6` chỉ trên local/staging fake-data sau khi runtime smoke pass; ghi p50/p95/p99, throughput, 429 và RSS.

## 5. Kết luận phát hành

### Quyết định: **NO-GO**

Không được đưa bản hiện tại vào Production vì chưa có artifact frontend production, chưa có kiểm chứng runtime DB/RLS/pgTAP, chưa có API smoke/E2E và chưa có bằng chứng load. Đây là kết luận theo gate, không phải kết luận rằng các test đã pass là không hợp lệ: Rust workspace 404/404 và frontend unit 37/37 đều đã pass trong phiên này.

### Điều kiện để chuyển sang GO cho Pilot

1. Build frontend thành công và lưu artifact/hash.
2. Chạy DB reset/pgTAP trên môi trường disposable hoặc được phê duyệt; xác nhận RLS/Zero-PII/revoke/audit rules.
3. Khởi động runtime HTTPS và đạt smoke test 10 điểm trong runbook.
4. Chạy Playwright E2E desktop/mobile cho 3 nhóm vai trò, không có console/pageerror/network lỗi bất thường hoặc tràn ngang.
5. Quyết định xử lý/chấp nhận có người chịu trách nhiệm cho `cargo audit` warning và duplicate dependencies.
6. Cập nhật lại tài liệu này bằng bằng chứng lệnh mới, rồi mới chốt GO Pilot.

## 6. Lệnh không được chạy trong phiên

- Không đọc/in `.env`, `.env.prod` hoặc secrets.
- Không chạy `supabase db reset`, không chạy destructive migration trên dữ liệu thử nghiệm.
- Không chạy load test trên Internet hoặc target ngoài phạm vi.
- Không commit, push hoặc tag.
