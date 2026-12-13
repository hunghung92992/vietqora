# Kế hoạch Gói 3.1A — EQA Backend M22

- **Ngày:** 2026-12-13 (+07)
- **Phạm vi:** Giai đoạn 3, Gói 3.1A — `MOD-011 /eqa`, migration tăng tiến `M22`, backend EQA và kiểm thử Postgres thật.
- **Nguồn chuẩn:** `WEB_SPEC.md` (`v3.0-RS`), `docs/IMPLEMENTATION_PLAN.md`, `docs/reference/Requirements/QCLAB_MERGED_MODULES_SPECIFICATION.md`, `docs/reference/Requirements/MOD-002_PHASE6B_CALC_AND_TEST_VECTORS.md`.
- **Mục tiêu:** Bổ sung EQA ISO 13528 có đa mẫu/đa mức trong cùng một đợt, hai tầng Peer Group, luồng A/B → `LOCKED`, liên kết EQA FAIL → CAPA không tạo trùng, Zero-PII, RLS đa Lab và Audit Hash Chain.
- **Ranh giới:** Kế hoạch này chỉ chuẩn bị Gói 3.1A. Không sửa vùng khóa `/capa`, không sửa migration `M00`–`M21`, không triển khai `M23` hoặc 22 Protocol Plugin trong gói này.
- **Nguyên tắc thi công:** TDD trước mã sản phẩm; mọi file mã mới/chỉnh sửa giữ dưới `300` dòng bằng cách tách module; không `.unwrap()`/`.expect()` trên đường chạy runtime; mọi truy vấn nghiệp vụ qua `TenantTx` và có `tenant_id` tường minh.

## 0. Trạng thái nền và quyết định kiến trúc

1. `M00`–`M21` là lịch sử bất biến. `M22` là migration tăng tiến duy nhất cho thay đổi EQA của gói này.
2. Giữ nguyên crate `crates/vietqora-calc-engine`; thêm module `src/eqa/` thuần Rust, `#![forbid(unsafe_code)]`, không I/O/DB/HTTP.
3. Giữ `crates/vietqora-api/src/routes/mod011_capa.rs` trong vùng khóa. EQA chỉ gọi bốn helper `pub(crate)` đã có, không refactor CAPA:
   - `ensure_capa_enabled`;
   - `ensure_capa_zero_pii_text`;
   - `ensure_capa_zero_pii_json`;
   - `next_ticket_code`.
4. Tất cả thống kê, dữ liệu biểu đồ, xu hướng và giá trị `u_bias` kéo cho MU phải JOIN `eqa_rounds` và có điều kiện `r.phase <> 'VOID'`. Không dùng `results_json` hoặc số liệu cache để né điều kiện này.
5. `VOID` là trạng thái loại khỏi thống kê và là trạng thái bất biến; chỉ `LOCKED` mới có thể mở lại qua quyền `REOPEN_LOCKED_PERIOD`, lý do bắt buộc và audit high-risk.
6. `M22` không thay đổi tên bảng hoặc các cột nghiệp vụ hiện hữu ngoài các bổ sung được liệt kê ở Task 1. Dữ liệu QUAL được chuẩn hóa ở lớp engine/API; phần payload định tính được lưu trong cấu trúc JSON hiện hữu theo hợp đồng repository, không thêm cột ngoài danh sách M22 nếu chưa có phê duyệt riêng.

## 1. Task 1 — Migration `M22` và pgTAP guards

### 1.1. File dự kiến và giới hạn

- Tạo `supabase/migrations/<timestamp>_m22_eqa_multi_sample_guards.sql`, mục tiêu `<300` dòng.
- Tạo `supabase/tests/10_eqa_m22_guards.test.sql`, mục tiêu `<300` dòng.
- Không chạm `20261202000007_m07_eqa_and_capa.sql` hay bất kỳ migration cũ.

### 1.2. Thay đổi schema chính xác

1. Trên `public.eqa_results`, thêm đúng cột:
   - `sample_code varchar(64) NOT NULL DEFAULT 'S1'`.
2. Thêm `CHECK eqa_results_sample_code_check`:
   - `btrim(sample_code) = sample_code`;
   - không rỗng;
   - độ dài ký tự `1..64`;
   - không chứa ký tự điều khiển, `|`, `/`, `\`;
   - không khớp phân đoạn ASTM/HL7 `P|` hoặc `PID|`, không chứa marker PII do `app` Zero-PII guard quy định.
3. Thay unique nghiệp vụ hiện tại bằng:
   - `UNIQUE (tenant_id, round_id, sample_code, test_id, peer_tier)`;
   - giữ `UNIQUE (tenant_id, id)` để phục vụ FK kép và truy vấn tenant-safe.
4. Kiểm tra và giữ nguyên FK kép cùng tenant:
   - `(tenant_id, round_id) REFERENCES eqa_rounds (tenant_id, id) ON DELETE RESTRICT`;
   - `(tenant_id, test_id) REFERENCES test_catalogs (tenant_id, id) ON DELETE RESTRICT`;
   - test phải chứng minh không thể dùng `round_id` hoặc `test_id` của Lab khác.
5. Trên `public.eqa_rounds`, thay `eqa_rounds_phase_check` bằng tập trạng thái:
   - `PHASE_A_SUBMIT`, `PHASE_B_EVAL`, `LOCKED`, `VOID`.
   - Không đổi tên các trạng thái cũ hoặc dữ liệu cũ.
6. Bổ sung index tenant-safe cho các truy vấn mới:
   - `(tenant_id, round_id, phase, sample_code, test_id)` qua quan hệ round;
   - `(tenant_id, test_id, sample_code)` nếu query planner cần, chỉ sau khi đo/query plan.

### 1.3. Bất biến, quyền và trigger

1. `REVOKE DELETE ON public.eqa_results FROM vietqora_api, anon, authenticated`.
2. Giữ quyền `INSERT`/`UPDATE` tối thiểu theo policy hiện hữu; không cấp quyền trực tiếp cho `anon` hoặc `authenticated`.
3. `app.eqa_rounds_guard_locked()` và `app.eqa_results_guard_round_locked()` phải được tạo/cập nhật với:
   - `SECURITY DEFINER`;
   - `SET search_path = pg_catalog, public, app`;
   - kiểm tra `TG_OP`, `OLD`, `NEW` an toàn cho `INSERT`/`UPDATE`/`DELETE`;
   - `VOID`: cấm mọi UPDATE/DELETE/INSERT kết quả mới thuộc đợt đã VOID;
   - `LOCKED`: cấm sửa/xóa/thêm thông thường; chỉ cho phép transition reopen được API kiểm quyền, có `REOPEN_LOCKED_PERIOD`, lý do hợp lệ và audit;
   - mọi thao tác DELETE vẫn bị chặn bởi REVOKE/trigger, kể cả Super.
4. Trigger không tin cậy giá trị `app.permission_flags` cho việc bypass tùy ý; API phải xác thực quyền trước, DB chỉ cho đúng transition được thiết kế.
5. RLS `ENABLE` + `FORCE` giữ nguyên; mọi policy mới phải dùng `tenant_id = app.current_tenant_id()` và không tạo nhánh bỏ qua tenant cho `SUPER_ADMIN`.

### 1.4. Danh sách assert bắt buộc trong `10_eqa_m22_guards.test.sql`

- Migration chạy được sau M00–M21 và không sửa lịch sử.
- Có cột `sample_code`, `NOT NULL`, default chính xác `'S1'`.
- Backfill các dòng cũ thành `S1` không tạo duplicate ngoài dự kiến.
- Hai mẫu `S1`/`S2` cùng `round_id` + `test_id` + `peer_tier` được phép; duplicate cùng 5 khóa bị từ chối.
- Hai tenant có cùng `sample_code`/`round_id`/`test_id` UUID khác nhau không ảnh hưởng nhau.
- FK chéo tenant cho `round_id` và `test_id` bị từ chối.
- `sample_code` rỗng, có khoảng trắng biên, control character, `PID|`, `P|` và PII marker bị từ chối.
- `phase = 'VOID'` hợp lệ; mọi SELECT thống kê mẫu fixture VOID phải bị loại bởi predicate chuẩn.
- `eqa_rounds` và `eqa_results` ở `LOCKED`/`VOID` không thể UPDATE/DELETE trái phép.
- `LOCKED -> PHASE_B_EVAL` chỉ thành công khi GUC quyền có `REOPEN_LOCKED_PERIOD` và API truyền lý do; `VOID` không reopen.
- `DELETE` dưới `vietqora_api` bị từ chối; `anon`/`authenticated` không có quyền trực tiếp.
- RLS/tenant context không đọc được dữ liệu Lab B từ Lab A.
- Trigger function có `prosecdef = true` và `proconfig` chứa search path bắt buộc.

## 2. Task 2 — `vietqora-calc-engine::eqa` và test vectors

### 2.1. File dự kiến và TDD

- Tạo `crates/vietqora-calc-engine/src/eqa/mod.rs`, `metrics.rs`, `peer.rs`, mỗi file dưới `300` dòng.
- Đăng ký module trong `src/lib.rs` và giữ public API nhỏ.
- Tạo `crates/vietqora-calc-engine/tests/eqa_test_vectors.rs`, dưới `300` dòng.
- Viết test đỏ trước cho `TV-027`, `TV-028`, sau đó triển khai để xanh; thêm property tests cho tính hữu hạn và tính đối xứng dấu.

### 2.2. Hợp đồng tính toán

`EqaAssessmentInput` phải có `assessment_type` (`QUANT`, `SEMI_QUANT`, `QUAL`), `sample_code`, giá trị Lab, peer group và tham số độ không đảm bảo. Kết quả có `z_score`, `sdi`, `bias_pct`, `en_score`, `verdict`, `flags`, `peer_tier` và `is_assessable`.

1. **QUANT**:
   - `z = (lab_value - peer_mean) / peer_sd`;
   - `sdi` dùng cùng sai lệch chuẩn peer group được chọn;
   - `%Bias = (lab_value - peer_mean) / peer_mean * 100`, chỉ tính khi `peer_mean != 0`;
   - `En = (lab_value - assigned_value) / sqrt(U_lab^2 + U_ref^2)`;
   - `|z| < 2` → `PASS`, `2 <= |z| < 3` → `WARNING`, `|z| >= 3` → `FAIL`;
   - `|En| <= 1` → `PASS`, lớn hơn `1` → `FAIL`.
2. **SEMI_QUANT**:
   - nhận thang bậc chuẩn hóa và/hoặc ordinal numeric;
   - tính điểm theo bậc khi provider cho phép; không giả vờ tính `%Bias` nếu không có đại lượng liên tục;
   - kết quả phải nêu `flags` về quy đổi bậc và giới hạn diễn giải.
3. **QUAL**:
   - chuẩn hóa token kết quả, so sánh exact sau canonicalization;
   - không dùng Z/SDI/En cho dữ liệu không định lượng; verdict dựa trên phù hợp/không phù hợp peer result;
   - payload QUAL được serialize theo hợp đồng repository mà không chứa PII.
4. **Hai tầng Peer Group**:
   - `ALL_METHODS` và `SAME_INSTRUMENT` tính độc lập trên cùng `sample_code`, `test_id`;
   - không được fallback âm thầm từ `SAME_INSTRUMENT` sang `ALL_METHODS`; trả `MISSING_PEER_GROUP` nếu thiếu.
5. **Biên bắt buộc**:
   - mọi input/output không hữu hạn (`NaN`, `+Inf`, `-Inf`) → lỗi miền có mã ổn định, không panic;
   - `peer_sd <= 0` → `ZERO_PEER_SD`, `is_assessable=false`, không trả PASS;
   - mẫu thiếu/`None` → `MISSING_SAMPLE_VALUE`;
   - mẫu sai loại hoặc thiếu assigned/uncertainty cần thiết → lỗi validation tường minh;
   - mẫu QUAL/SEMI_QUANT không có đủ peer data → cờ không đánh giá được, không `.unwrap()`.

### 2.3. Vector kiểm chứng

- `TV-027a`: `X=5.75`, mean `5.50`, SD `0.10` → `Z=2.5`, `%Bias=4.545455%`, `WARNING`.
- `TV-027b`: `X=5.85` → `Z=3.5`, `FAIL`.
- `TV-028a`: `X=5.80`, mean `5.50`, `U_lab=.24`, `U_ref=.18` → denominator `.30`, `En=1.0`, `PASS` tại biên.
- `TV-028b`: `X=5.81` → `En=1.033333`, `FAIL`.
- Vectors thêm cho hai peer tier, nhiều `sample_code`, `sd=0`, `NaN/Inf`, thiếu mẫu, `mean=0`, QUAL khớp/không khớp và SEMI_QUANT lệch một bậc.
- Sai số số học mục tiêu `<1e-9` cho giá trị xác định và `<1e-6` so với acceptance criteria EQA.

## 3. Task 3 — Repository và routes `/api/v1/eqa/*`

### 3.1. Tách file dưới 300 dòng

- `crates/vietqora-api/src/routes/eqa/mod.rs`: router, DTO dùng chung, validation, error mapping.
- `programs.rs`: chương trình/provider.
- `rounds.rs`: lifecycle A/B, lock, void, reopen, summary.
- `results.rs`: nhập/sửa/tính kết quả, peer stats, chart data, trend và MU bias pull.
- `capa_link.rs`: endpoint tạo/truy vấn CAPA từ một EQA result.
- Repository SQL nằm ở các module nhỏ tương ứng trong `crates/vietqora-db/src/repo/`; không nhồi SQL vào handler.
- API router đăng ký trong `api_v1.rs`; không sửa `/capa` router ngoài wiring cần thiết.

### 3.2. Hợp đồng API và mã lỗi

Tất cả response thành công dùng `ApiResponse`; lỗi RFC 9457 có `code`, `detail`, `trace_id`. Auth/RLS/tenant guard chạy trước handler.

| Endpoint | Request chính | Response chính |
|---|---|---|
| `GET /api/v1/eqa/programs` | query `active`, `department`, `q` | `{items:[{id,provider_name,program_name,department,stat_method,is_active}],page}` |
| `POST /api/v1/eqa/programs` | `{provider_name,program_name,department,stat_method,ocr_template_json}` | `201 {id,...}` |
| `PATCH /api/v1/eqa/programs/{id}` | partial fields | `200 {id,...}` |
| `GET /api/v1/eqa/rounds` | query `program_id`, `phase`, `due_before`, `include_void=false` | `200 {items:[{id,round_code,phase,due_date,sample_count,fail_count}]}`; mặc định loại VOID |
| `POST /api/v1/eqa/rounds` | `{program_id,round_code,received_date,due_date}` | `201 {id,phase:"PHASE_A_SUBMIT"}` |
| `GET /api/v1/eqa/rounds/{id}` | — | round detail, chỉ số/tóm tắt không gồm VOID khi tính |
| `POST /api/v1/eqa/rounds/{id}/phase-b` | `{review_form_json}` | `200 {phase:"PHASE_B_EVAL",...}` |
| `POST /api/v1/eqa/rounds/{id}/lock` | `{approval_note,expected_sha256}` | `200 {phase:"LOCKED",integrity_hash}` |
| `POST /api/v1/eqa/rounds/{id}/void` | `{reason}` | `200 {phase:"VOID",audit_id}`; chỉ role/quyền nghiệp vụ phù hợp |
| `POST /api/v1/eqa/rounds/{id}/reopen` | `{reason}` | `200 {phase:"PHASE_B_EVAL",reopened:true}`; bắt buộc `REOPEN_LOCKED_PERIOD` |
| `GET /api/v1/eqa/rounds/{id}/results` | query `sample_code`, `test_id`, `peer_tier`, `include_void` | `{items:[{id,sample_code,test_id,peer_tier,metrics,verdict}]}` |
| `POST /api/v1/eqa/rounds/{id}/results` | `{sample_code,test_id,assessment_type,lab_value,peer_mean,peer_sd,assigned_value,u_lab,u_ref,qualitative}` | `201 {id,metrics,verdict}`; duplicate 5-key → `409` |
| `PATCH /api/v1/eqa/results/{id}` | mutable assessment fields | `200 {id,metrics,verdict}`; locked/void → `409` |
| `GET /api/v1/eqa/rounds/{id}/statistics` | query `peer_tier`, `test_id`, `sample_code` | `{peer_groups,results,fail_count,warning_count}`; SQL bắt buộc `phase <> 'VOID'` |
| `GET /api/v1/eqa/rounds/{id}/charts` | query chart type | `{series:[...],excluded_void_rounds:true}`; không trả dữ liệu VOID |
| `GET /api/v1/eqa/results/{id}/mu-bias` | — | `{u_bias,source_round_id,source_sample_code,peer_tier}`; không tìm thấy dữ liệu hợp lệ → `404` |
| `POST /api/v1/eqa/results/{id}/capa` | `{reason, risk_level?}` | `201/200 {capa_id,ticket_code,source_ref_id}`; idempotent |
| `GET /api/v1/eqa/results/{id}/capa` | — | `{linked:boolean,capa:null|{id,ticket_code,status}}` |
| `GET /api/v1/eqa/rounds/{id}/review-form` | — | PDF `XN.QTQL.016-BM.01`, metadata SHA-256 |
| `GET /api/v1/eqa/rounds/{id}/export.zip` | — | ZIP 4 thư mục, SHA-256, chỉ dữ liệu tenant hiện tại |

Mã lỗi chuẩn phải được test: `401 UNAUTHORIZED`, `403 FORBIDDEN` (VIEWER/Cấp 2/thiếu flag), `404 NOT_FOUND` (không lộ cross-tenant), `409 CONFLICT` (duplicate, locked, invalid transition, race), `422 VALIDATION_ERROR`/`PII_REJECTED`/`NON_FINITE_NUMBER`/`MISSING_SAMPLE`/`ZERO_PEER_SD`/`INTEGRITY_MISMATCH`.

### 3.3. Tệp bằng chứng và lifecycle

1. Bốn slot whitelist: `NOTICE_GUIDANCE`, `PHASE_A_SUBMISSION`, `PHASE_B_PEER_REPORT`, `REVIEW_FORM_CORRECTION_EVIDENCE`.
2. Gọi lại luồng file hiện hữu `presign` → client PUT → `commit`; EQA handler kiểm `owner_module = 'MOD-011'`, `owner_id = round_id`, slot hợp lệ và prefix chính xác `vietqora-evidence/{tenant_id}/MOD-011/{round_id}/...`.
3. Không cấp presign cho `VIEWER`/Cấp 2; file là tùy chọn và không chặn submit/lock nếu nghiệp vụ không yêu cầu.
4. A: nhập và khóa dữ liệu nộp; B: QA xem/đánh giá peer groups; Trưởng khoa/LAB_ADMIN phê duyệt → tính snapshot SHA-256 → `LOCKED`.
5. Reopen chỉ qua endpoint riêng, cờ `REOPEN_LOCKED_PERIOD`, lý do tối thiểu, audit high-risk; mọi thống kê sau reopen vẫn loại round `VOID`.
6. Phiếu `XN.QTQL.016-BM.01` lấy đúng hai peer tier, hiển thị sample_code, dấu `VOID`/loại trừ minh bạch, footer hash và không chứa PII.

## 4. Task 4 — Khép vòng EQA FAIL → CAPA, chống race

1. `POST /eqa/results/{id}/capa` mở một `TenantTx` duy nhất cho toàn bộ đọc khóa, kiểm tra, insert/link và audit.
2. Sau `require_write`, module enabled và Zero-PII, khóa đúng dòng:
   - `SELECT ... FROM eqa_results WHERE tenant_id=$tenant AND id=$result FOR UPDATE`;
   - JOIN `eqa_rounds` và xác nhận round không `VOID`, result thuộc tenant;
   - chỉ cho `WARNING`/`FAIL` theo policy; không cho CAPA từ kết quả PASS.
3. Trong cùng transaction tìm CAPA hiện hữu theo `source_type='EQA'`, `source_ref_id=result_id`, có tenant tường minh; nếu có trả cùng bản ghi (idempotent).
4. Nếu chưa có, gọi `next_ticket_code` (advisory lock), tạo `capa_tickets` với `source_ref_id = eqa_result_id`, `part_a_json` chỉ chứa mã hệ thống, `sample_code`, round/test và metrics đã kiểm soát PII; gọi `ensure_capa_zero_pii_json` trước INSERT.
5. Gọi đúng bốn helper `pub(crate)` hiện hữu, không sao chép logic:
   - `ensure_capa_enabled`;
   - `ensure_capa_zero_pii_text`;
   - `ensure_capa_zero_pii_json`;
   - `next_ticket_code`.
6. Ghi Audit Hash Chain trong cùng transaction bằng `append_audit_log`, action `EQA_CREATE_CAPA`, `is_high_risk` theo verdict/risk; commit chỉ khi insert CAPA, link và audit cùng thành công.
7. Integration test dùng hai request đồng thời cùng `result_id` (`tokio::join!`), chứng minh chỉ có một ticket, không có race làm mất link, cả hai response cùng ticket sau retry/đọc committed.

## 5. Task 5 — Integration test Postgres thật

### 5.1. File và nguyên tắc

- Tạo `crates/vietqora-api/tests/mod011_eqa.rs`, dưới `300` dòng bằng fixture/helper nhỏ hoặc module phụ nếu cần.
- Chạy DB thật theo harness hiện hữu, seed không PII, `RUST_TEST_THREADS=1` cho suite toàn workspace nhưng test race phải dùng pool nhiều connection.
- Không chỉnh test cũ để che lỗi; mỗi lỗi phát hiện thêm một regression assertion.

### 5.2. Ma trận bắt buộc

1. **RBAC/API**:
   - `LAB_ADMIN`: tạo program/round/result, chuyển A/B, lock, tạo CAPA, export.
   - `LAB_STAFF`: đọc và nhập dữ liệu theo quyền; không lock/reopen/approve nếu thiếu quyền.
   - `VIEWER`: GET được dữ liệu tenant; mọi POST/PATCH/lock/reopen/CAPA/presign trả `403`.
2. **Flag**:
   - QA không có `REOPEN_LOCKED_PERIOD` → `403`;
   - Trưởng khoa/LAB_ADMIN có cờ + lý do hợp lệ → reopen `200`;
   - thiếu lý do, lý do quá ngắn hoặc đổi VOID → `422`/`409`.
3. **Đa mẫu/đa mức**:
   - cùng round/test có `S1` và `S2`, cả `ALL_METHODS` và `SAME_INSTRUMENT`;
   - duplicate 5-key trả `409`; khác sample/peer tier được phép;
   - thống kê theo sample_code không gộp nhầm các mức.
4. **VOID exclusion**:
   - tạo round VOID có result FAIL; summary/chart/trend/MU bias không đếm và không kéo u_bias;
   - API detail có thể hiển thị trạng thái VOID nhưng phải gắn `excluded_from_statistics=true`.
5. **Zero-PII và biên toán học**:
   - sample_code/text chứa `P|`, `PID|`, số điện thoại/CCCD marker → `422 PII_REJECTED`;
   - `NaN`, `Inf`, thiếu sample, `sd=0`, mean zero → mã lỗi ổn định, không panic.
6. **IDOR**:
   - Lab A không đọc/sửa round/result/file/CAPA của Lab B;
   - UUID hợp lệ của Lab B trả `404`, không tiết lộ existence qua `403` khác biệt.
7. **Race CAPA**:
   - hai request `tokio::join!` vào cùng EQA FAIL;
   - assert đúng một `capa_tickets` theo tenant/source ref, đúng link, đúng một audit action nghiệp vụ.
8. **Audit chain**:
   - sau lock/reopen/CAPA, gọi `/api/v1/audit-logs/verify-chain`;
   - response `VALID`, không thiếu mắt xích, `prev_hash/current_hash` liên tục.
9. **Bằng chứng và export**:
   - whitelist đủ 4 slot, prefix tenant đúng, slot sai bị `422`;
   - export review form/ZIP trả SHA-256 và không chứa PII; không bắt buộc file để submit hợp lệ.

## 6. Thứ tự thực hiện và cổng nghiệm thu

1. Tạo test pgTAP đỏ cho Task 1 → viết M22 → `npx -y supabase db reset && npx -y supabase test db`.
2. Tạo test engine đỏ cho Task 2 → viết module EQA → `cargo fmt --all -- --check`, `cargo test -p vietqora-calc-engine`, `cargo clippy --workspace --all-targets -- -D warnings`.
3. Chốt DTO/repository/API contract → triển khai routes từng file → test API unit/integration theo từng endpoint.
4. Thực hiện Task 4 trước khi mở rộng export; khóa race và audit bằng test vĩnh viễn.
5. Chạy Task 5 trên Postgres thật; sau mỗi lần sửa lỗi chạy lại toàn bộ backend.
6. Gate của Gói 3.1A: `cargo check --workspace && cargo test --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `npx -y supabase db reset && npx -y supabase test db`, và integration `mod011_eqa` đạt 100%.
7. Chỉ sau khi người dùng duyệt kết quả Gói 3.1A mới lập kế hoạch/triển khai Gói 3.2 (`M23`, `MOD-002`); không mở code M23 trong lượt này.
