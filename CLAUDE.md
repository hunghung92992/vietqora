# VIETQORA — LUẬT THÉP VẬN HÀNH XƯỞNG AI (`v3.0-RS`)

## 1. Nguồn chân lý duy nhất (Single Source of Truth)
- **`WEB_SPEC.md` (`v3.0-RS`, thư mục gốc)** là tài liệu đặc tả chuẩn duy nhất (*Master Baseline*), thay thế hoàn toàn `docs/WEB_SPEC.md` (`v2.1`). Luôn đọc `WEB_SPEC.md` trước khi thiết kế, viết mã hoặc chỉnh sửa bất kỳ phân hệ nào.
- Đối chiếu kiến trúc thi công, 43 bảng CSDL, ánh xạ tái sử dụng và lộ trình từng bước trong `docs/IMPLEMENTATION_PLAN.md` (`v3.0-RS`), cùng tài liệu nền trong `docs/reference/` (`Data_Architecture`, `Evidence`, `Requirements`, `Research`, `UI_UX`, `Workflows`).
- Tuyệt đối **không dùng Python, FastAPI, NumPy, SciPy** và **không dùng tên sản phẩm/tiền tố cũ (`XN360`, `xn360-*`)**; toàn bộ thương hiệu là **VIETQORA** và tiền tố crate là **`vietqora-*`**.

## 2. Kiến trúc bắt buộc (`v3.0-RS` — 9 Crate `vietqora-*` + Supabase Hybrid + React 19)

### 2.1. Rust Cargo Workspace (9 crate `vietqora-*`, khởi tạo lũy tiến theo 5 Giai đoạn)
- `crates/vietqora-domain`: Thực thể miền, Value Objects, Type-State (`LAB-01..05`, `LOCKED`), RBAC + 7 `permission_flags` + `scoped_permissions`, kiểu **Zero-PII** (`Newtype`), mã lỗi `RFC 9457`.
- `crates/vietqora-db`: Lớp truy vấn **SQLx** (PostgreSQL 16/17), `TenantTx` RLS Guard (hạ quyền về role `vietqora_api NOBYPASSRLS`), repository chuẩn hóa, bộ ghi/kiểm tra `Audit Hash Chain`.
- `crates/vietqora-calc-engine`: Toàn bộ động cơ toán học phòng xét nghiệm thuần Rust (`#![forbid(unsafe_code)]`, `IEEE 754 f64`, 0 I/O, hỗ trợ target `wasm32`) — Westgard 12 quy tắc + `7T` + Across-Level, Six Sigma, CUSUM, Youden, OPSpecs, EQA `ISO 13528`, 2429-BYT Scorer, và kiến trúc Plugin **`ProtocolRegistry` (22 chuẩn CLSI/ISO)**. Bắt buộc TDD & đối chiếu test vector chuẩn.
- `crates/vietqora-storage`: Client **Supabase Storage S3-compatible** (`S3_ENDPOINT`) hỗ trợ cô lập prefix `{tenant_id}/...`, quy trình tải tệp 2 bước `presign` → `commit` xác thực **`SHA-256`**.
- `crates/vietqora-api`: Máy chủ REST + SSE/WebSocket bằng **Axum + Tokio + Tower** (`utoipa` OpenAPI 3.1), tầng xác thực **Supabase Auth Hybrid**, RBAC 2 lớp + Scoped Permissions, Zero-PII middleware.
- `crates/vietqora-reports`: Xuất báo cáo PDF vector (`typst` native), Excel đa sheet (`rust_xlsxwriter`), đóng gói `.zip` kèm mã băm `SHA-256`. *(Khởi tạo ở Giai đoạn 2–3)*
- `crates/vietqora-worker`: Tiến trình nền Tokio cho cảnh báo 6 nguồn, leo thang 3 tầng, `Quiet Hours`, `Daily Digest`, backup AES-256 và gửi Email/Zalo/Telegram. *(Khởi tạo ở Giai đoạn 4)*
- `crates/vietqora-edge-bridge`: Tệp thực thi tĩnh tại PXN (`tokio-serial`, TCP, File watcher, parser `nom`/`winnow` lọc sạch 100% PII, hộp đen `SQLite WAL`, đồng bộ ngoại tuyến). *(Khởi tạo ở Giai đoạn 2)*
- `crates/vietqora-lis-sim`: Trình giả lập máy xét nghiệm (`ASTM`/`HL7`/ASCII qua TCP, COM ảo, File Drop) cho kiểm thử tự động. *(Khởi tạo ở Giai đoạn 2)*
- **Nguyên tắc YAGNI:** Chỉ khởi tạo các crate đúng theo giai đoạn thi công trong `docs/IMPLEMENTATION_PLAN.md`; không tạo crate rỗng/thừa ở Giai đoạn 1.

### 2.2. Hạ tầng Supabase Hybrid (PostgreSQL RLS + Auth Hybrid + Storage S3)
- **CSDL (`supabase/migrations/`):** Quản lý đủ **43 bảng dữ liệu** chuẩn `v3.0-RS` trên cụm Supabase cục bộ (`http://127.0.0.1:54321`, DB `127.0.0.1:54322`), bắt buộc bật `ENABLE ROW LEVEL SECURITY` và `FORCE ROW LEVEL SECURITY` trên 43/43 bảng, kiểm chứng bằng **`pgTAP`**. Thu hồi toàn bộ quyền truy cập trực tiếp `public` từ `anon`/`authenticated`.
- **Supabase Auth Hybrid:** `public.users.id` liên kết `1-to-1` tới `auth.users(id)` (`ON DELETE RESTRICT`). `vietqora-api` xác minh JWT qua Supabase **JWKS** đồng thời thực thi lớp nghiệp vụ bắt buộc:
  - Đăng nhập kép **Email hoặc Mã NV (`employee_code`)** qua `POST /api/v1/auth/login`.
  - Chống dò mật khẩu 2 tầng: **sai 5 lần khóa 1 phút**, **sai lần thứ 11 khóa 30 phút** (ghi nhận vào `auth_sessions_log`).
  - **Auto-Lock 30 phút** (`1.800s`) giữ nguyên dữ liệu nhập dở + mở khóa qua `POST /api/v1/auth/unlock`.
  - **TOTP 2FA** (`totp_secret_enc`) và **`Super Lab Switcher`** có phiên kiểm toán `super_lab_sessions`.
- **Supabase Storage S3-compatible (2 bước):** Tải tệp bắt buộc qua `POST /api/v1/files/presign` (kiểm tra quyền 2 lớp + chặn `VIEWER`/Cấp 2 + khóa prefix `{tenant_id}/...`) → Client PUT thẳng lên `S3_ENDPOINT` → `POST /api/v1/files/commit` (xác minh object tồn tại + đối chiếu **`SHA-256`** mới chuyển `COMMITTED`).

### 2.3. Bảo mật cốt lõi: Phân quyền 2 lớp, Zero-PII & `Audit Hash Chain`
- **Phân quyền 2 lớp + Scoped Permissions:**
  - *Lớp 1 (RBAC):* 3 loại tài khoản (`ACC-001` Super / `ACC-002` Lab Admin / `ACC-003` Thành viên Lab) và 6 vai trò (`SUPER_ADMIN`, `LAB_ADMIN`, `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`).
  - *Lớp 2 (7 Cờ nhạy cảm — `permission_flags`):* `VIEW_INVENTORY_FINANCIAL`, `EMERGENCY_UNLOCK_HARDLOCK`, `REOPEN_LOCKED_PERIOD`, `APPROVE_VALIDATION_DOSSIER`, `MANAGE_LIS_BRIDGE_SANDBOX`, `EXPORT_RAW_BI_DATA`, `VIEW_EXPORT_AUDIT_LOGS`.
  - *Phạm vi (`scoped_permissions` JSONB):* Phân quyền chi tiết cho 12 ngăn Tủ 2429-BYT (`MOD-004`), Quản lý SOP (`/documents`) và 6 phân hệ Tri thức (`MOD-005..010`).
  - *Khóa chỉ đọc 2 lớp:* `VIEWER` và người dùng Cấp 2 bị ẩn toàn bộ nút ghi/tải lên/duyệt ở UI **và** bị chặn `403 Forbidden` ở Axum Middleware + RLS + `files/presign`.
- **Zero-PII tuyệt đối:** Cấm lưu mọi định danh bệnh nhân (họ tên, CCCD, ngày sinh, phân đoạn `P`/`PID` của ASTM/HL7); cưỡng chế ở kiểu dữ liệu Rust, Tower middleware, Edge Bridge và `CHECK` constraint DB.
- **`Audit Hash Chain` bất biến (`audit_logs` & `inv_stock_transactions`):**
  - Bảo vệ 3 lớp: `CREATE RULE` chặn tuyệt đối `UPDATE` và `DELETE` (kể cả `SUPER_ADMIN`), `REVOKE UPDATE, DELETE` trên role ứng dụng, và chuỗi băm mật mã `SHA-256` ($H_n = \text{SHA256}(H_{n-1} \parallel \text{timestamp} \parallel \text{actor} \parallel \text{action} \parallel \text{before\_json} \parallel \text{after\_json})$) có endpoint `POST /api/v1/audit-logs/verify-chain`.

### 2.4. Frontend (`web/`) & Design System `Clinical Compact`
- Ngăn xếp: **React 19 + TypeScript (Vite)** + **Tailwind CSS** + **shadcn/ui** + **Apache ECharts** + **Three.js** (`MOD-007`) + **TanStack Query** + **React Hook Form + Zod**.
- **`Clinical Compact`:** Nền `#F8FAFC`, bề mặt thẻ `#FFFFFF`, viền mảnh `#E2E8F0`, thương hiệu `#0F4C81`, màu trạng thái ngữ nghĩa (`#16A34A` Đạt, `#D97706` Cảnh báo, `#DC2626` Lỗi/`Hard-Lock`, `#6D28D9` Super/`LOCKED SHA-256`).
- **Mật độ & Bảng số liệu:** Chiều cao dòng bảng `36–40px`; mọi cột số định lượng bắt buộc bật `font-variant-numeric: tabular-nums` và căn phải.
- **Tương tác Form (`Right Drawer`):** Toàn bộ thao tác `+ Thêm mới`, `Sửa`, `Chi tiết`, `Duyệt` mở **Right Drawer** (`480px` cho form gọn, `720px` cho form phức tạp); chỉ dùng `Confirm Dialog` nhỏ cho hành động không thể hoàn tác.
- **Taste Skill & Modern Web Guidance:** Không gradient lòe loẹt/đổ bóng nặng; đạt Core Web Vitals (`INP < 200ms`, `CLS = 0`), hỗ trợ điều hướng bàn phím (`Tab`, `Enter`, `Esc`, `Ctrl+K`, `F9`), đáp ứng 3 breakpoint (`Desktop ≥ 1024px`, `Tablet 768–1023px`, `Mobile ≤ 767px`) và tiếng Việt có dấu chuẩn xác.

### 2.5. Quy chuẩn Giao diện Tối giản theo Vai trò (`LAB_STAFF` & `VIEWER`) — Bắt buộc mọi phân hệ
- **Loại bỏ nhiễu kỹ thuật IT:** Tuyệt đối không hiển thị mã/nhiễu nội bộ (`MOD-xxx`, `LAB-04`, `ACC-003`, chỉ báo `API · ms`, nút `Ctrl+K` trên Header, chân trang `Zero-PII · RLS 43 bảng`, các mục menu `GĐ 2/3/4/5` chưa có chức năng thật) đối với `LAB_STAFF` và `VIEWER`. Header của 2 vai trò này chỉ giữ đúng 4 cụm thiết yếu: **Logo + Tên cơ quan / Khoa XN**, **Chuông cảnh báo**, **Nút Khóa màn hình**, và **Tài khoản / Đăng xuất** (nhãn tiếng Việt gọn: `Kỹ thuật viên`, `Chỉ xem`). Tự ẩn tiêu đề nhóm Sidebar khi nhóm không còn mục khả dụng và đồng bộ bộ lọc vào `QuickSearchDialog`.
- **Trang chủ `/dashboard` tách theo công việc:** `LAB_STAFF` hiển thị bảng việc trong ca (lối tắt thao tác hằng ngày) + cảnh báo thật (cận HSD, tồn tối thiểu, bảo trì/hiệu chuẩn); `VIEWER` chỉ hiển thị thẻ chỉ số đọc nhanh + lối tắt tra cứu (không tiền, không nút ghi, không bảng cờ quyền); `LAB_ADMIN` / `TRUONG_KHOA` / `QA` / `SUPER_ADMIN` giữ góc nhìn quản trị đầy đủ.
- **Tinh gọn trong từng phân hệ:** Với `VIEWER`, ẩn hoàn toàn cột `Thao tác` trống và thanh nút ghi ở mọi bảng; ẩn các tab cấu hình/quản trị (như Mapping LIS với `VIEWER` hoặc `LAB_STAFF` thiếu cờ `MANAGE_LIS_BRIDGE_SANDBOX`) và tự co giãn `grid-cols-*` để các tab còn lại dàn đều 100% chiều ngang. Với `LAB_STAFF`, đối chiếu đúng quyền backend (như `can_approve_lot`) để ưu tiên thao tác ca hằng ngày và ẩn nút kiểm duyệt/quản trị khi không có quyền.

## 3. Phân tầng Xưởng AI 3 lớp (Claude Code + Antigravity `agy` + CI/CD)

### Tầng 3 — Claude Code (Kiến trúc sư & Kiểm định cuối) — BẮT BUỘC XỬ LÝ TRỰC TIẾP:
- Thiết kế kiến trúc 9 crate, SQL schema 43 bảng + RLS + `CREATE RULE`, `TenantTx`, toàn bộ `vietqora-calc-engine` (`ProtocolRegistry` 22 chuẩn & IQC/EQA/2429).
- Tầng bảo mật: Supabase Auth Hybrid (đăng nhập kép, khóa 5/11 lần, Auto-Lock 30p, TOTP 2FA), JWKS Verifier, RBAC 2 lớp + Scoped Permissions, Zero-PII Guard, `Audit Hash Chain`, `vietqora-storage` (`presign`/`commit` `SHA-256`).
- Sửa lỗi biên dịch/lỗi khó, review toàn bộ `git diff` sau mỗi lần `agy` chạy, quyết định thiết kế cuối cùng và báo cáo pha.

### Tầng 2 — Google Antigravity `agy` qua skill `delegate-agy` — VIỆC TRUNG BÌNH LẶP LẠI:
- Sinh CRUD boilerplate theo mẫu handler/repository/DTO đã chốt.
- Dựng component form/Right Drawer/bảng React theo chuẩn `Clinical Compact` + `shadcn/ui`.
- Viết thêm unit test, integration test skeleton và dữ liệu seed (không PII) theo spec.
- **Quy tắc bắt buộc:** Sau mỗi lần `agy` chạy xong, Claude Code phải:
  1. Kiểm tra `git diff` đầy đủ.
  2. Đối chiếu với `WEB_SPEC.md` (`v3.0-RS`) và `docs/IMPLEMENTATION_PLAN.md`.
  3. Chạy `cargo check --workspace && cargo test --workspace` (và `npm --prefix web run build` nếu chạm `web/`) và sửa lỗi.

### Tầng 1 — Tự động hóa CI/CD (Tác vụ cơ học):
- Chạy `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo audit`, `cargo deny`.
- Build artifact, chạy `npx supabase db reset` và bộ test `pgTAP` trên migration mới.

### Ma trận phân loại tác vụ:
| Loại tác vụ | Giao cho |
| :--- | :--- |
| Kiến trúc 9 crate, RLS 43 bảng, Auth Hybrid, Storage SHA-256, `Audit Hash Chain`, `calc-engine` | Tầng 3 (Claude) |
| CRUD boilerplate, test seed, Right Drawer/form/bảng `Clinical Compact` | Tầng 2 (`agy`) |
| `fmt` / `clippy` / `audit` / `pgTAP` / deploy | Tầng 1 (CI) |

## 4. Quy tắc sử dụng MCP & Plugin đã cài
- **Context7 MCP:** Tra cứu tài liệu phiên bản mới nhất của Axum, SQLx, React 19, Vite, shadcn/ui, Apache ECharts, Three.js, Typst trước khi viết code — không đoán API cũ.
- **Supabase MCP:** Kiểm tra trực tiếp bảng, cột, migration, `CREATE RULE` và chính sách RLS trên cụm Supabase cục bộ (`http://127.0.0.1:54321`).
- **Superpowers:** Lập kế hoạch rõ ràng, làm theo từng bước nhỏ (`1.1`, `1.2`, …) và tuân thủ TDD với mọi hàm tính toán & bảo mật.
- **Taste Skill & Modern Web Guidance:** Thiết kế giao diện y khoa `Clinical Compact` sắc nét, mật độ dữ liệu hợp lý, `tabular-nums`, Right Drawer `480px`/`720px`, hỗ trợ tiếng Việt có dấu chuẩn xác.
- **Playwright MCP & Chrome DevTools MCP:** Mở trình duyệt kiểm chứng luồng người dùng thực tế, xác nhận `0` lỗi Console và `0` lỗi Network 4xx/5xx.
- **Claude-BugHunter & `cargo audit`:** Rà soát lỗ hổng bảo mật, phân quyền 2 lớp, rò rỉ đa Lab (IDOR) và chuỗi băm kiểm toán trước khi chốt mỗi giai đoạn.

### 4.1. Quy chuẩn Kích hoạt Skill, Plugin & MCP (Bắt buộc cho mọi bước Backend & Frontend)

| Giai đoạn / Phạm vi | Skill, Plugin & MCP bắt buộc kích hoạt | Tiêu chí vượt cổng (Gate) |
| :--- | :--- | :--- |
| **Trước khi viết mã (Mọi bước)** | `Superpowers` (`brainstorming` / `writing-plans` / `test-driven-development`), **`Context7 MCP`** (tra API mới nhất), **`Supabase MCP`** (đối chiếu schema/RLS thực tế) | Kế hoạch rõ ràng bám sát `WEB_SPEC.md` (`v3.0-RS`); không đoán API cũ hay tên cột DB. |
| **Mọi bước Backend (`crates/*`, `supabase/*`)** | **`Claude-BugHunter`** (`bug-hunter`) + **`code-quality-reviewer` (`Astrys` / `code-reviewer`)**, `verification-before-completion` | Soát bắt buộc: tách biệt Pre-auth vs `TenantTx` RLS, atomic counter/race condition, IDOR chéo Lab, chống brute-force/replay, không lộ bí mật/Zero-PII. **Vá dứt điểm 100% phát hiện `Critical`/`High`** + bổ sung test ghim; chạy sạch `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` (`0` cảnh báo). |
| **Mọi bước Frontend (`web/*`)** | **`Taste Skill`** (`frontend-design`) + **`Modern Web Guidance`**, **`Playwright MCP`** / **`Chrome DevTools MCP`** (`browser-testing`, `a11y-debugging`), **`code-quality-reviewer` (`Astrys`)** | Tuân thủ `Clinical Compact` (`tabular-nums`, Right Drawer `480px`/`720px`, 3 breakpoint, tiếng Việt chuẩn); kiểm chứng luồng thực tế trên trình duyệt đạt `0` lỗi Console & `0` lỗi Network 4xx/5xx ngoài dự kiến; `npm --prefix web run build` sạch. |
| **Chốt pha / Phát hành** | `Claude-BugHunter`, `security-auditor`, `cargo audit`, `npx supabase db reset` + `pgTAP` | Báo cáo luôn kèm mục riêng kết quả kiểm định từ `Claude-BugHunter` & `Code-Quality-Reviewer/Astrys` (hoặc Playwright/DevTools) trước khi người dùng xác nhận commit. |

## 5. Cổng chất lượng & An toàn bắt buộc
- Không bao giờ đọc, in hoặc hardcode bí mật trong `.env`; chỉ đọc tên biến từ `.env.example`.
- Không tự nhận "đã xong" nếu chưa chạy thành công:
  - Backend: `cargo check --workspace && cargo test --workspace`
  - Frontend: `npm --prefix web run build`
  - Database: `npx supabase db reset` chạy sạch từ đầu + toàn bộ test `pgTAP` đạt 100%.
- Mỗi bước hoàn thành cần báo cáo ngắn gọn: danh sách tệp thay đổi, kết quả chạy test/build và đề xuất bước tiếp theo để người dùng xác nhận trước khi sang bước mới.

### 5.1. Vùng Bất Biến Đã Khóa (Sau mốc `phase-2-complete`)
- **Cơ sở dữ liệu (`supabase/migrations/`):** Khóa cứng toàn bộ lịch sử từ `M00` đến `M21`. Tuyệt đối KHÔNG chỉnh sửa các file migration đã chốt; mọi thay đổi schema từ Giai đoạn 3 trở đi phải tạo migration tăng tiến mới (`M22+`).
- **Phân hệ đã hoàn thiện & vượt Hardening Gate:** Khóa vùng ổn định gồm `MOD-003` (`/iqc`), `MOD-013` (`/lis-bridge`, `crates/vietqora-edge-bridge`, `crates/vietqora-lis-sim`), cùng các vùng đã khóa trước đó (`MOD-014`, `/catalogs`, `/capa`). Chỉ được phép tác động khi có yêu cầu sửa lỗi hồi quy rõ ràng và bắt buộc kèm bài test tự động khóa lỗi.

### 5.2. Quy Tắc Bắt Buộc Khi Kết Thúc Một Giai Đoạn Lớn (`Phase-End Hardening Gate`)
Tuyệt đối KHÔNG mở giai đoạn mới khi giai đoạn hiện tại chưa đạt PASS 100% đủ 5 tầng kiểm chứng:
1. **DB & RLS (`M00` đến mốc hiện tại):** `npx -y supabase db reset && npx -y supabase test db` PASS 100% (đủ độ phủ RLS, `REVOKE DELETE`, chặn `anon`, Zero-PII, khóa `SET search_path` cho mọi hàm `SECURITY DEFINER`).
2. **Backend Rust & Bảo mật:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1` (bao gồm integration test Postgres thật & E2E), và `cargo audit` đạt 0 lỗ hổng (`0 vulnerabilities`).
3. **Frontend & Bundle:** `npm --prefix web run typecheck && npm --prefix web run build` đạt 0 lỗi; không dùng `any`/`@ts-ignore`/`@ts-expect-error`; route mới dùng `React.lazy` + `ErrorBoundary`.
4. **Kiểm thử trình duyệt tự động xuyên suốt (Playwright):** Quét toàn bộ phân hệ từ Giai đoạn 1 đến hiện tại trên Desktop (`1440×900`) và Mobile (`375×812`) với đủ 3 nhóm vai trò (`LAB_ADMIN`, `LAB_STAFF`, `VIEWER`), yêu cầu `0 console.error`, `0 pageerror`, `0` lỗi Network bất thường, `0` tràn ngang (`scrollWidth <= innerWidth`) và khớp RBAC 3 lớp.
5. **Kỷ luật sửa lỗi & Vệ sinh kiến trúc (`1 lỗi = 1 test vĩnh viễn`):** Nếu phát hiện bất kỳ sai sót nào phải dừng chuyển giai đoạn, lập kế hoạch sửa dứt điểm, viết test tự động khóa lỗi rồi chạy lại toàn bộ 5 tầng. Giữ file mô-đun gọn (`< 400` dòng), không `.unwrap()`/`.expect()` trên đường dẫn runtime, cập nhật `HANDOFF.md`, làm sạch working tree và chờ người dùng trực tiếp chốt commit + gắn Git tag mốc giai đoạn.

## Quy ước Giao ca Tự động (AGY ⇄ Codex)
- **Đầu phiên:** Luôn đọc `HANDOFF.md` (nếu có ở thư mục gốc) và chạy `git status --short` trước khi thao tác để nối tiếp đúng trạng thái, không làm lại việc phiên trước đã xong.
- **Cuối phiên:** Trước khi kết thúc báo cáo, luôn ghi đè cập nhật ngắn gọn vào `HANDOFF.md` theo đủ 5 mục cố định (Thông tin phiên, Đã hoàn thành, Trạng thái kiểm chứng, Việc cần làm tiếp, Vùng cấm đụng). Không thêm `HANDOFF.md` vào Git và không tự chạy `git commit`/`git push`.
