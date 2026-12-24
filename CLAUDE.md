# VIETQORA — LUẬT THÉP VẬN HÀNH XƯỞNG AI (`v3.0-RS`)

## 1. Nguồn Chân Lý & Bất Biến Thương Hiệu
- **Single Source of Truth:** Luôn đọc `WEB_SPEC.md` (`v3.0-RS`, thư mục gốc — thay thế `docs/WEB_SPEC.md` `v2.1`) trước khi thiết kế, viết mã hoặc chỉnh sửa. Đối chiếu schema 43 bảng & lộ trình tại `docs/IMPLEMENTATION_PLAN.md` (`v3.0-RS`) và `docs/reference/` (`Data_Architecture`, `Evidence`, `Requirements`, `Research`, `UI_UX`, `Workflows`).
- **Cấm tuyệt đối:** Không dùng Python/FastAPI/NumPy/SciPy; không dùng thương hiệu/tiền tố cũ (`XN360`, `xn360-*`). Toàn bộ thương hiệu là **VIETQORA**, tiền tố crate là **`vietqora-*`**.
- **Môi trường phát triển:** Frontend (`web/`) chạy trực tiếp trên Windows PowerShell; Rust (`crates/`) & Supabase chạy qua WSL2 (`wsl -e bash -lc "cd /mnt/e/HUNG/Newapp/vietqora && <lệnh>"`).

## 2. Kiến Trúc Bắt Buộc (`v3.0-RS`)

### 2.1. Rust Cargo Workspace (9 Crate `vietqora-*`, khởi tạo lũy tiến theo YAGNI)
| Crate (`crates/`) | GĐ | Trách nhiệm lõi |
| :--- | :---: | :--- |
| `vietqora-domain` | 1 | Entities, Value Objects, Type-State (`LAB-01..05`, `LOCKED`), RBAC + 7 `permission_flags` + `scoped_permissions`, Zero-PII (`Newtype`), lỗi `RFC 9457`. |
| `vietqora-db` | 1 | SQLx (PostgreSQL 16/17), `TenantTx` RLS Guard (hạ quyền `vietqora_api NOBYPASSRLS`), repository chuẩn, `Audit Hash Chain`. |
| `vietqora-calc-engine` | 1 | Thuần Rust (`#![forbid(unsafe_code)]`, `IEEE 754 f64`, 0 I/O, hỗ trợ `wasm32`): Westgard 12 luật + `7T` + Across-Level, Six Sigma, CUSUM, Youden, OPSpecs, EQA `ISO 13528`, 2429-BYT Scorer, Plugin `ProtocolRegistry` (22 chuẩn CLSI/ISO). Bắt buộc TDD + test vector chuẩn. |
| `vietqora-storage` | 1 | Supabase Storage S3 (`S3_ENDPOINT`), khóa prefix `{tenant_id}/...`, tải tệp 2 bước `presign` → `commit` xác thực `SHA-256`. |
| `vietqora-api` | 1 | Axum + Tokio + Tower REST + SSE/WS (`utoipa` OpenAPI 3.1), Supabase Auth Hybrid, RBAC 2 lớp + Scoped Permissions, Zero-PII middleware. |
| `vietqora-reports` | 2–3 | PDF vector (`typst`), Excel đa sheet (`rust_xlsxwriter`), đóng gói `.zip` kèm `SHA-256`. |
| `vietqora-edge-bridge` | 2 | Static binary tại PXN (`tokio-serial`, TCP, File watcher, parser `nom`/`winnow` lọc sạch 100% PII, hộp đen `SQLite WAL`, đồng bộ ngoại tuyến). |
| `vietqora-lis-sim` | 2 | Giả lập máy XN (`ASTM`/`HL7`/ASCII qua TCP, COM ảo, File Drop) cho kiểm thử tự động. |
| `vietqora-worker` | 4 | Tokio nền: cảnh báo 6 nguồn, leo thang 3 tầng, `Quiet Hours`, `Daily Digest`, backup AES-256, Email/Zalo/Telegram. |

### 2.2. Hạ Tầng Supabase Hybrid
- **PostgreSQL RLS (`supabase/migrations/`):** Cụm cục bộ `http://127.0.0.1:54321` (DB `127.0.0.1:54322`); đủ **43 bảng** chuẩn `v3.0-RS`, bật `ENABLE` + `FORCE ROW LEVEL SECURITY` trên 43/43 bảng, kiểm chứng bằng `pgTAP`; thu hồi toàn bộ quyền trực tiếp `public` từ `anon`/`authenticated`.
- **Supabase Auth Hybrid:** `public.users.id` liên kết `1-to-1` tới `auth.users(id)` (`ON DELETE RESTRICT`); xác minh JWT qua JWKS + nghiệp vụ tại `vietqora-api`:
  - Đăng nhập kép **Email / Mã NV (`employee_code`)** (`POST /api/v1/auth/login`).
  - Khóa chống dò 2 tầng: **sai 5 lần khóa 1 phút**, **sai lần 11 khóa 30 phút** (ghi `auth_sessions_log`).
  - **Auto-Lock 30 phút** (`1.800s`) giữ nguyên dữ liệu nhập dở + `POST /api/v1/auth/unlock`; **TOTP 2FA** (`totp_secret_enc`); **`Super Lab Switcher`** (`super_lab_sessions`).
- **Storage S3 2 bước:** `POST /api/v1/files/presign` (kiểm quyền 2 lớp, chặn `VIEWER`/Cấp 2, khóa prefix `{tenant_id}/...`) → Client PUT thẳng lên `S3_ENDPOINT` → `POST /api/v1/files/commit` (xác minh object + đối chiếu `SHA-256` mới chuyển `COMMITTED`).

### 2.3. Bảo Mật Cốt Lõi: Phân Quyền 2 Lớp, Zero-PII & `Audit Hash Chain`
- **Phân quyền 2 lớp + Scoped Permissions:**
  - *Lớp 1 (RBAC):* `ACC-001` Super / `ACC-002` Lab Admin / `ACC-003` Thành viên Lab; 6 vai trò: `SUPER_ADMIN`, `LAB_ADMIN`, `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`.
  - *Lớp 2 (7 `permission_flags`):* `VIEW_INVENTORY_FINANCIAL`, `EMERGENCY_UNLOCK_HARDLOCK`, `REOPEN_LOCKED_PERIOD`, `APPROVE_VALIDATION_DOSSIER`, `MANAGE_LIS_BRIDGE_SANDBOX`, `EXPORT_RAW_BI_DATA`, `VIEW_EXPORT_AUDIT_LOGS`.
  - *Phạm vi (`scoped_permissions` JSONB):* 12 ngăn 2429-BYT (`MOD-004`), `/documents`, 6 phân hệ Tri thức (`MOD-005..010`).
  - *Khóa chỉ đọc 2 lớp:* `VIEWER` & Cấp 2 bị ẩn toàn bộ nút ghi/tải lên/duyệt ở UI **và** chặn `403 Forbidden` ở Axum + RLS + `files/presign`.
- **Zero-PII tuyệt đối:** Cấm lưu định danh bệnh nhân (họ tên, CCCD, ngày sinh, phân đoạn `P`/`PID` của ASTM/HL7) — cưỡng chế ở kiểu Rust, Tower middleware, Edge Bridge và `CHECK` DB.
- **`Audit Hash Chain` bất biến (`audit_logs` & `inv_stock_transactions`):** Bảo vệ 3 lớp: `CREATE RULE` chặn `UPDATE`/`DELETE` (kể cả `SUPER_ADMIN`), `REVOKE UPDATE, DELETE` trên role ứng dụng, và chuỗi `SHA-256` ($H_n = \text{SHA256}(H_{n-1} \parallel \text{timestamp} \parallel \text{actor} \parallel \text{action} \parallel \text{before\_json} \parallel \text{after\_json})$) kiểm chứng qua `POST /api/v1/audit-logs/verify-chain`.

### 2.4. Frontend (`web/`) & Design System `Clinical Compact`
- **Ngăn xếp:** React 19 + TypeScript (Vite) + Tailwind CSS + shadcn/ui + Apache ECharts + Three.js (`MOD-007`) + TanStack Query + React Hook Form + Zod.
- **`Clinical Compact` & `Taste Skill`:** Nền `#F8FAFC`, thẻ `#FFFFFF`, viền `#E2E8F0`, thương hiệu `#0F4C81`, trạng thái (`#16A34A` Đạt, `#D97706` Cảnh báo, `#DC2626` Lỗi/`Hard-Lock`, `#6D28D9` Super/`LOCKED SHA-256`). Không gradient lòe loẹt/bóng nặng; bảng cao `36–40px`/dòng, cột số bật `font-variant-numeric: tabular-nums` và căn phải; `+ Thêm mới`/`Sửa`/`Chi tiết`/`Duyệt` mở **Right Drawer** (`480px` gọn / `720px` phức tạp), `Confirm Dialog` chỉ cho hành động không hoàn tác. Đạt Core Web Vitals (`INP < 200ms`, `CLS = 0`), điều hướng phím (`Tab`, `Enter`, `Esc`, `Ctrl+K`, `F9`), 3 breakpoint (`Desktop ≥ 1024px`, `Tablet 768–1023px`, `Mobile ≤ 767px`), tiếng Việt có dấu chuẩn.

### 2.5. Quy Chuẩn Giao Diện Tối Giản Theo Vai Trò (`LAB_STAFF` & `VIEWER`)
- *Bỏ nhiễu IT:* Cấm hiện `MOD-xxx`, `LAB-04`, `ACC-003`, `API · ms`, nút `Ctrl+K` trên Header, chân trang `Zero-PII · RLS 43 bảng`, và mục `GĐ 2/3/4/5` chưa có chức năng thật. Header chỉ giữ 4 cụm: **Logo + Tên cơ quan / Khoa XN**, **Chuông cảnh báo**, **Nút Khóa màn hình**, **Tài khoản / Đăng xuất** (`Kỹ thuật viên`, `Chỉ xem`). Tự ẩn tiêu đề nhóm Sidebar trống và đồng bộ bộ lọc vào `QuickSearchDialog`.
- *Tách `/dashboard` theo việc:* `LAB_STAFF` hiển thị việc trong ca + cảnh báo thật (cận HSD, tồn tối thiểu, BT/HC); `VIEWER` chỉ hiện thẻ chỉ số đọc nhanh + lối tắt tra cứu (không tiền, không nút ghi, không bảng cờ quyền); quản trị (`LAB_ADMIN`/`TRUONG_KHOA`/`QA`/`SUPER_ADMIN`) giữ góc nhìn đầy đủ.
- *Tinh gọn trong từng phân hệ:* Với `VIEWER`, ẩn cột `Thao tác` trống, thanh nút ghi và các tab cấu hình (như Mapping LIS với `VIEWER` hoặc `LAB_STAFF` thiếu `MANAGE_LIS_BRIDGE_SANDBOX`), tự co giãn `grid-cols-*` đủ 100% chiều ngang. Với `LAB_STAFF`, đối chiếu quyền backend (như `can_approve_lot`) để ưu tiên thao tác ca hằng ngày và ẩn nút kiểm duyệt/quản trị.

## 3. Phân Tầng Xưởng AI 3 Lớp
| Tầng | Phạm vi trách nhiệm | Kiểm định bắt buộc |
| :--- | :--- | :--- |
| **Tầng 3 — Claude Code** *(Kiến trúc sư & Kiểm định cuối)* | Kiến trúc 9 crate, SQL 43 bảng + RLS + `CREATE RULE`, `TenantTx`, `vietqora-calc-engine`, toàn bộ tầng bảo mật (Auth Hybrid, JWKS, RBAC 2 lớp/Scoped, Zero-PII, `Audit Hash Chain`, Storage `SHA-256`), sửa lỗi khó, review `git diff` sau `agy`, quyết định thiết kế & báo cáo pha. | Trực tiếp duyệt và chốt chất lượng trước khi bàn giao. |
| **Tầng 2 — Antigravity `agy`** *(`delegate-agy`)* | CRUD boilerplate theo mẫu đã chốt, Right Drawer/form/bảng React `Clinical Compact` + `shadcn/ui`, skeleton unit/integration test & seed không PII. | Sau khi `agy` xong, Claude Code **bắt buộc**: soi đủ `git diff`, đối chiếu `WEB_SPEC.md` & `IMPLEMENTATION_PLAN.md`, chạy `cargo check/test --workspace` (+ `npm --prefix web run build` nếu chạm `web/`). |
| **Tầng 1 — CI/CD** | `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo audit`, `cargo deny`, build artifact, `npx supabase db reset` + `pgTAP`. | Chặn merge/deploy nếu bất kỳ bước nào đỏ. |

## 4. Quy Chuẩn Skill, MCP & Cổng Chất Lượng
- **Kỷ luật kiểm thử bắt buộc (Rust & E2E):** **Sau mỗi lần sửa, chạy `fmt`, `clippy`, `nextest` (và `cargo test --doc` vì `nextest` không chạy doctest). Không xóa hoặc nới lỏng test để cho qua; test lỗi thì báo nguyên nhân trước.**
  - Bộ công cụ kiểm định Rust: `rust-analyzer` (plugin `rust-analyzer-lsp@claude-plugins-official`), `cargo nextest run`, `cargo test --doc`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo llvm-cov`, `cargo audit`, `cargo deny check`.
  - Thư viện kiểm thử đề xuất khi viết/mở rộng test: `axum-test` (API Axum), `proptest` (logic tính toán/parser), `insta` (snapshot JSON/HTML).
  - Giao diện & Tải: giữ **Playwright** (lưu bộ test vĩnh viễn trong repo để chạy lại không tốn token) + **Chrome DevTools** cho UI/a11y; dùng **`oha`** (nhanh) và **`k6`** (kịch bản nhiều bước) để test tải **chỉ chạy trên local/staging với dữ liệu giả, tuyệt đối không chạy trên bản thật**.
- **Bí mật & An toàn:** Không bao giờ đọc, in hoặc hardcode bí mật từ `.env` (chỉ đọc tên biến từ `.env.example`). Không tự nhận "đã xong" khi chưa chạy xanh đủ kiểm chứng.
- **Báo cáo mỗi bước:** Luôn liệt kê tệp thay đổi, kết quả test/build, phát hiện từ `Claude-BugHunter` & `Code-Quality-Reviewer/Astrys` (hoặc Playwright/DevTools), và đề xuất bước tiếp theo chờ người dùng xác nhận.
- **Frontend Design Quality:** Với mọi thay đổi `web/*`, bắt buộc đối chiếu `frontend-design` (ý đồ thị giác đặc thù sản phẩm, không dùng mẫu SaaS chung) và `apple-design` (HIG về khả năng tiếp cận, phân cấp, điều hướng, trạng thái bấm, chuyển động và modal). `modern-web-guidance` được đọc trực tiếp từ `.agents/skills/modern-web-guidance/guides/`, không gọi `npx` trong quy trình kiểm định local.
- **Kiểm toán bảo mật cuối Phase:** `recon-skills` chỉ được dùng cho kiểm toán phòng thủ có ủy quyền trên cụm local `127.0.0.1` hoặc staging được phê duyệt; không chạy recon trên Internet hoặc mục tiêu ngoài phạm vi.
- **Ngoại lệ có kiểm soát:** `langbot-app/langbot` chỉ được triển khai như sidecar Docker tách rời tại `deploy/langbot/`, giao tiếp duy nhất qua API/MCP Read-Only của `vietqora-api`; không trộn Python vào `crates/`, không nối thẳng tới PostgreSQL/Supabase hoặc S3.

| Phạm vi | Skill / Plugin / MCP bắt buộc | Tiêu chí vượt cổng (Gate) |
| :--- | :--- | :--- |
| **Trước khi viết mã** | `Superpowers` (`brainstorming`/`writing-plans`/`test-driven-development`), **Context7 MCP** (tra API mới nhất: Axum, SQLx, React 19, Vite, shadcn/ui, ECharts, Three.js, Typst), **Supabase MCP** (đối chiếu schema/RLS thực tế tại `127.0.0.1:54321`) | Kế hoạch rõ bám `WEB_SPEC.md`; không đoán API cũ hay tên cột DB. |
| **Backend (`crates/*`, `supabase/*`)** | **Claude-BugHunter** (`bug-hunter`), **code-quality-reviewer** (`Astrys`/`code-reviewer`), `verification-before-completion` | Soát Pre-auth vs `TenantTx`, atomic counter/race, IDOR chéo Lab, brute-force/replay, Zero-PII/không lộ secret. Vá **100% Critical/High** + thêm test ghim; `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` (`0` cảnh báo). |
| **Frontend (`web/*`)** | **`frontend-design` + `apple-design`**, **`Modern Web Guidance`** (đọc trực tiếp `.agents/skills/modern-web-guidance/guides/`), **Playwright MCP** / **Chrome DevTools MCP** (`browser-testing`, `a11y-debugging`), **code-quality-reviewer** (`Astrys`) | Đạt chuẩn `Clinical Compact` (§2.4) & tối giản theo vai trò (§2.5), có phản hồi bấm/chuyển động tôn trọng `prefers-reduced-motion`; `0` lỗi Console & `0` Network 4xx/5xx bất thường trên trình duyệt; `npm --prefix web run build` sạch. |
| **Chốt pha / Phát hành** | `Claude-BugHunter`, `security-auditor`, **`recon-skills` (chỉ local `127.0.0.1`/staging được ủy quyền)**, `cargo audit`, `npx supabase db reset` + `pgTAP` | Vượt đủ 5 tầng `Phase-End Hardening Gate` (§5.2) trước khi người dùng chốt commit & tag. |

## 5. Vùng Bất Biến & Cổng Kết Thúc Giai Đoạn

### 5.1. Vùng Đã Khóa (Sau mốc `phase-2-complete`)
- **CSDL (`supabase/migrations/`):** Khóa cứng `M00`–`M21`. Tuyệt đối không sửa file migration cũ; mọi thay đổi từ Giai đoạn 3 trở đi tạo migration tăng tiến mới (`M22+`).
- **Phân hệ ổn định đã khóa:** `MOD-003` (`/iqc`), `MOD-013` (`/lis-bridge`, `vietqora-edge-bridge`, `vietqora-lis-sim`), `MOD-014`, `/catalogs`, `/capa`. Chỉ tác động khi có yêu cầu sửa lỗi hồi quy rõ ràng kèm test tự động khóa lỗi.

### 5.2. `Phase-End Hardening Gate` (Bắt buộc PASS 100% trước khi mở giai đoạn mới)
1. **DB & RLS (`M00`..hiện tại):** `npx -y supabase db reset && npx -y supabase test db` PASS 100% (RLS 100%, `REVOKE DELETE`, chặn `anon`, Zero-PII, `SET search_path` cho mọi `SECURITY DEFINER`).
2. **Backend Rust & Bảo mật:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1` (gồm Postgres thật & E2E), và `cargo audit` đạt `0 vulnerabilities`.
3. **Frontend & Bundle:** `npm --prefix web run typecheck && npm --prefix web run build` `0` lỗi; cấm `any`/`@ts-ignore`/`@ts-expect-error`; route mới dùng `React.lazy` + `ErrorBoundary`.
4. **Playwright E2E xuyên suốt:** Quét toàn bộ phân hệ từ GĐ 1 đến hiện tại trên Desktop (`1440×900`) & Mobile (`375×812`) với 3 nhóm vai trò (`LAB_ADMIN`, `LAB_STAFF`, `VIEWER`): `0 console.error`, `0 pageerror`, `0` lỗi Network bất thường, `0` tràn ngang (`scrollWidth <= innerWidth`), khớp RBAC 3 lớp.
5. **Kỷ luật sửa lỗi & Vệ sinh mã (`1 lỗi = 1 test vĩnh viễn`):** Có lỗi phải dừng chuyển pha, sửa dứt điểm + thêm test khóa lỗi + chạy lại cả 5 tầng. File mô-đun `< 400` dòng; không `.unwrap()`/`.expect()` trên đường runtime; cập nhật `HANDOFF.md`, làm sạch working tree và chờ người dùng chốt commit + Git tag.
6. **Kiểm toán phòng thủ cuối Phase:** Khi được phê duyệt, chạy bộ `recon-skills` chỉ đối với `127.0.0.1` hoặc staging được ủy quyền; phải ghi rõ phạm vi, không quét Internet/mục tiêu ngoài phạm vi và không coi kết quả recon là thay thế cho kiểm thử ứng dụng, RLS hoặc RBAC.

## 6. Quy Ước Giao Ca Tự Động (`AGY ⇄ Codex`)
- **Đầu phiên:** Luôn đọc `HANDOFF.md` (nếu có) và chạy `git status --short` để nối tiếp đúng trạng thái.
- **Cuối phiên:** Ghi đè ngắn gọn vào `HANDOFF.md` đủ **5 mục cố định** (`Thông tin phiên`, `Đã hoàn thành`, `Trạng thái kiểm chứng`, `Việc cần làm tiếp`, `Vùng cấm đụng`). Không thêm `HANDOFF.md` vào Git; không tự chạy `git commit`/`git push`/`git tag`.
