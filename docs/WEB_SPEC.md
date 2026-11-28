# HIẾN PHÁP DỰ ÁN VIETQORA — WEB_SPEC v2.1 (ARCHITECTURE & BRAND OVERRIDE)

> **QUY TẮC ƯU TIÊN TUYỆT ĐỐI (ĐỌC ĐẦU TIÊN):**
> Mọi đề xuất cũ về Python, FastAPI, NumPy, SciPy hoặc tên dự án cũ bên dưới đều **ĐƯỢC GHI ĐÈ** bởi bản v2.1 này. Toàn bộ yêu cầu nghiệp vụ (18 phân hệ `MOD-001`–`MOD-018`, 43 bảng dữ liệu kèm RLS, 28 phép tính phòng xét nghiệm, các quy tắc nghiệp vụ `WS-BR-*` và đối chiếu `docs/reference/`) được **GIỮ NGUYÊN 100%**.

## 1. Định danh sản phẩm
- **Tên hệ thống:** **VIETQORA** (Nền tảng SaaS quản lý chất lượng & vận hành phòng xét nghiệm theo ISO 15189).
- **Kho tài liệu đối chiếu bắt buộc:** `docs/reference/` (`Data_Architecture`, `Evidence`, `Requirements`, `Research`, `UI_UX`, `Workflows`).

## 2. Kiến trúc công nghệ bắt buộc (v2.1 — Thuần Rust + Supabase + React)
- **Backend (Rust Cargo Workspace):**
  - Web API: **Rust + Axum + Tokio + Tower** (`crates/api`).
  - Truy vấn CSDL an toàn biên dịch: **SQLx** (PostgreSQL async, migration quản lý tại `supabase/migrations/`).
  - Động cơ tính toán thuần Rust: **`crates/calc-engine`** (triển khai đủ 28 phép tính thuần Rust, không gọi Python/NumPy/SciPy, 100% unit test đối chiếu sai số chuẩn).
  - Mô hình & kiểu dùng chung: **`crates/shared`** (Serde, Validator, Error types).
- **Cơ sở dữ liệu & Xác thực:**
  - **Supabase** (PostgreSQL 17 + Supabase Auth JWKS + Supabase Storage S3 + Row Level Security bắt buộc trên toàn bộ 43 bảng).
  - Môi trường cục bộ: `http://127.0.0.1:54321` (API), `postgresql://postgres:postgres@127.0.0.1:54322/postgres` (DB).
- **Frontend (`web/`):**
  - **React + TypeScript (Vite)** + **Tailwind CSS** + **shadcn/ui**.
  - Biểu đồ phòng xét nghiệm (Levey-Jennings, Westgard, xu hướng, dashboard): **Apache ECharts**.
  - Quản lý dữ liệu server & biểu mẫu: **TanStack Query** + **React Hook Form** + **Zod**.

---
<!-- NỘI DUNG NGHIỆP VỤ GỐC TỪ WEB_SPEC v2.0 BẮT ĐẦU TỪ ĐÂY -->

# WEB SPECIFICATION — XN360 UNIFIED PLATFORM (`v2.0-RS` — RUST EDITION)

- **Tài liệu:** `docs/WEB_SPEC_RUST.md` *(Chuyển đổi kiến trúc sang Rust Native từ bản chuẩn `docs/WEB_SPEC.md` `v2.0`)*
- **Phiên bản:** **`2.0-RS (Unified All-in-One — Kiến trúc Rust Native, bảo toàn 100% đặc tả v2.0)`**
- **Ngày chuẩn hóa gốc:** `2026-11-27` *(Phiên `RL-027`)*
- **Phạm vi:** Kiến trúc website tổng thể, mô hình tài khoản 3 tầng & RBAC hợp nhất, vòng đời phê duyệt Lab Multi-Tenant, luồng đăng nhập/điều hướng, cấu trúc đầy đủ **18 phân hệ (`MOD-001`–`MOD-018`)**, tích hợp LIS Edge Bridge (Static Binary Rust) & Edge Sync, kiến trúc Cargo Workspace/CSDL/API/toán học/kiểm thử và lộ trình triển khai.
- **Nguồn hợp nhất (100% tính năng, không bỏ sót):**
  1. **`XN360` (`AS-IS` — Khảo sát `RL-001`–`RL-024`, chiến dịch `CLOSED`):** 10 phân hệ nền tảng & tri thức xét nghiệm (`MOD-001`–`MOD-010`), IQC 5 bước `CLSI C24`, 8 chuẩn Xác nhận phương pháp CLSI/ISO, ISO 15189 & QĐ 2429-BYT (`PL-03`, `PL-06`), Tiêu bản `CC BY 4.0`, Thư viện XN, Mô phỏng 3D, Văn bản, Tin tức, Bài viết.
  2. **`QC Lab Manager Pro` (`RL-025`):** IQC nâng cao (`Closed/Open Expiry` 3 màu, Lập lịch & **Hard-Lock**, Westgard `7T` & Across-Level $R_{4s}$/$2_{2s}$, Sigma Dynamic Rules, Tabular `CUSUM`, `Youden Plot`, `OPSpecs`, xuất sổ ISO Excel/PDF), Ngoại kiểm EQA `ISO 13528` (`MOD-011`), CAPA 4 pha `5M` + Lock (`MOD-012`), Cầu nối LIS `RS232/TCP ASTM/HL7` lọc PII & Optional Offline Sync (`MOD-013`), RBAC 5 vai trò + `user_menu_settings` + Audit JSON `before_json`/`after_json`.
  3. **`WEB SPECIFICATION v1.1` (`RL-026`, nguồn `USER_SPECIFIED`):** Kiến trúc SaaS Multi-Tenant thương mại hóa, 03 loại tài khoản (`ACC-001` Super / `ACC-002` Lab Admin / `ACC-003` Thành viên Lab), vòng đời duyệt Lab (`LAB-01`–`LAB-05`), 18 quy tắc `WS-BR-001`–`018` và 5 phân hệ quản trị/vận hành Lab (`MOD-014` Thiết bị & Vật tư hóa chất, `MOD-015` Lịch sự kiện & Cảnh báo 6 nguồn, `MOD-016` Báo cáo thống kê BI, `MOD-017` Quản trị Hệ thống & Đa Lab, `MOD-018` Nhật ký Hệ thống UI).
- **Trạng thái tài liệu:** **`STANDARDIZED TO-BE SPECIFICATION (PROPOSED RUST DESIGN BASELINE — ZERO-CODE)`** *(bảo toàn tuyệt đối tách bạch nhãn `OBSERVED` / `USER_SPECIFIED` / `TO-BE` / `PROPOSED`; chưa khởi tạo mã nguồn `crates/` hoặc `app/`)*.

---

## 1. TỔNG QUAN HỆ THỐNG

### 1.1. Mô hình tổng thể
Website **XN360 Unified Platform** được xây dựng theo mô hình **Web-First SaaS đa phòng xét nghiệm (Multi-Tenant)** kết hợp **Cầu nối Thiết bị Cục bộ (`Local LIS Edge Bridge` — biên dịch thành tệp thực thi đơn thuần Rust)** và chế độ **Đồng bộ Ngoại tuyến Tùy chọn (`Optional Edge Offline Sync`)**.

Mỗi Phòng xét nghiệm (**Lab / Tenant**) là một đơn vị hoạt động độc lập, sở hữu:
- Tài khoản quản trị Lab riêng (`ACC-002`, quan hệ `1-to-1`).
- Danh sách thành viên Lab riêng (`ACC-003`).
- Hệ thống phân quyền riêng (RBAC 5 vai trò + ma trận quyền CRUD chi tiết từng cá nhân + tùy biến hiển thị menu).
- Dữ liệu nghiệp vụ riêng được cách ly tuyệt đối ở tầng kiểu dữ liệu ứng dụng (Rust Type-Level Tenant Guard) và **PostgreSQL Row-Level Security (RLS)**.
- Cấu hình quản lý riêng (tham số cảnh báo, đơn vị đo, bộ quy tắc Westgard, gói thuê bao).
- Khung **18 phân hệ nghiệp vụ thống nhất (`MOD-001`–`MOD-018`)** và không gian tri thức dùng chung toàn hệ thống.

Hệ thống có cấp quản lý cao nhất là tài khoản **Super (`ACC-001`)**, chịu trách nhiệm quản trị toàn hệ thống, kiểm soát vòng đời đăng ký/phê duyệt Lab mới, quản lý kho tri thức dùng chung và giám sát thương mại hóa.

### 1.2. Nguyên tắc hoạt động cốt lõi (Bất biến ở tầng biên dịch & vận hành)
1. Một hệ thống quản lý nhiều Lab độc lập (`Multi-Tenant SaaS`).
2. Mỗi tài khoản Lab (`ACC-002`) chỉ được quản trị **chính xác một Lab** (`WS-BR-003`).
3. Các Lab hoạt động độc lập, tuyệt đối không ảnh hưởng dữ liệu và cấu hình của nhau (`WS-BR-009`, `WS-BR-010`).
4. Các Lab dùng chung khung cấu trúc chức năng nhưng có cấu hình và dữ liệu riêng (`WS-BR-013`).
5. Tài khoản thành viên (`ACC-003`) chỉ hoạt động trong Lab được phân công và không thể tự chuyển Lab (`WS-BR-007`).
6. Tài khoản Super (`ACC-001`) có quyền quản trị toàn hệ thống và chọn/chuyển Lab qua `Lab Switcher` (`WS-BR-002`, `WS-BR-011`).
7. Lab đăng ký mới bắt buộc ở trạng thái chờ (`LAB-01 Pending`) và phải được Super phê duyệt trước khi hoạt động chính thức (`WS-BR-004`).
8. Kiến trúc sẵn sàng mở rộng thương mại hóa (gói thuê bao, hạn mức thành viên/thiết bị/lưu trữ — `WS-BR-014`).
9. **Cấm tuyệt đối lưu PII bệnh nhân (`BR-002`, `NFR-015`):** Cưỡng chế ở cả tầng kiểu dữ liệu (`Newtype` ẩn danh) lẫn `Tower` Middleware API & LIS Edge Bridge; chặn mọi định danh bệnh nhân (họ tên, CCCD, ngày sinh, phân đoạn `P` của ASTM/HL7); chỉ dùng mã QC ẩn danh.
10. **Tách biệt 3 phân hệ kỹ thuật cốt lõi (`WS-BR-015`–`018`):** `Xác nhận` (`MOD-002`), `Nội – Ngoại Kiểm` (`MOD-003`/`MOD-011`) và `2429-BYT` (`MOD-004`) liên kết nghiệp vụ chặt chẽ qua ID tham chiếu nhưng **giữ độc lập hoàn toàn về cấu trúc crate/schema**.
11. **Động cơ toán học cô lập thuần Rust (`xn360-calc-engine`):** Toàn bộ `28` phép tính (`CALC-001`–`028`) thực thi cô lập ở `IEEE 754 f64` với `#![forbid(unsafe_code)]` và `0` phụ thuộc HTTP/DB, kiểm chứng 100% theo chuẩn gốc CLSI/ISO/Westgard. Hỗ trợ biên dịch dùng chung cho cả Backend (Native) và trình duyệt/Edge (`WebAssembly / WASM`).
12. **Toàn vẹn kiểm toán chuẩn ISO 15189 (`NFR-013`, `NFR-020`):** Nhật ký hệ thống (`audit_events`, `sys_auth_sessions_log`) và hồ sơ CAPA/Xác nhận đã khóa (`LOCKED`) bất biến (`INSERT`-only), áp dụng mẫu **Type-State** trong Rust để loại trừ khả năng gọi thao tác sửa trên đối tượng đã khóa ngay tại lúc biên dịch.

### 1.3. Kiến trúc công nghệ Rust đề xuất (`TO-BE` — Trạng thái `PROPOSED`, `ADR-001`–`ADR-016`)

| Lớp kiến trúc | Ngăn xếp cũ (`v2.0` Python) | Ngăn xếp chuyển đổi (`v2.0-RS` Rust Native) | Lý do kỹ thuật & lợi ích cốt lõi |
| --- | --- | --- | --- |
| **Frontend Web** | `React + TypeScript + Apache ECharts` | **`React + TypeScript + Apache ECharts`** *(tùy chọn nâng cao: `Leptos` Rust/WASM + ECharts JS-interop)* | Giữ nguyên năng lực biểu đồ y sinh phức tạp (L-J, Youden, OPSpecs) và SSR SEO; cho phép nhúng trực tiếp `xn360-calc-engine` biên dịch sang **WASM** để xem trước biểu đồ tức thời. |
| **Backend & API** | `Python + FastAPI + Pydantic v2` | **`Rust + Axum + Tokio + Tower`** (`serde`, `validator`, `utoipa`) | Hiệu năng cao, bộ nhớ thấp, không có GIL; tự sinh OpenAPI 3.1 (`utoipa`), chuẩn lỗi `RFC 9457 Problem Details`, kiểm soát PII và RBAC ở tầng `Tower` middleware. |
| **Động cơ Toán học** | `NumPy + SciPy` | **`xn360-calc-engine` (Pure Rust: `statrs` + `nalgebra`)** | Chính xác `IEEE 754 f64`, `0` phụ thuộc I/O, không rò rỉ bộ nhớ, chạy nhanh gấp nhiều lần và dùng chung 1 codebase duy nhất cho Server, Edge Bridge & WASM. |
| **CSDL & ORM** | `PostgreSQL + SQLAlchemy + Alembic` | **`PostgreSQL + SQLx` (Compile-time Checked SQL + Migrations)** | Kiểm tra cú pháp SQL và kiểu cột trực tiếp với schema `43` bảng ngay khi biên dịch; cưỡng chế `PostgreSQL RLS` qua wrapper `TenantTx`. |
| **Báo cáo Excel/PDF** | `openpyxl` + HTML/WeasyPrint | **`rust_xlsxwriter` + `typst` (nhúng) + `plotters`/`resvg`** | Xuất sổ ISO `.xlsx` (nhúng đồ thị L-J) và `.pdf` hoàn toàn không cần headless browser; tốc độ render mili-giây, kết xuất nhất quán (deterministic). |
| **Xác thực & TLS** | `OAuth2/OIDC` + `TLS 1.3` | **`openidconnect` + `jsonwebtoken` + `argon2` + `ed25519-dalek` + `rustls`** | Toàn bộ lớp mã hóa và `TLS 1.3` thuần Rust (`rustls`), loại bỏ hoàn toàn bề mặt tấn công bộ nhớ của OpenSSL; ký `Edge Device Token` bằng `Ed25519`. |
| **LIS Edge Bridge** | Dịch vụ `Python` tại LAN PXN | **`xn360-edge-bridge` (Single Static Rust Binary)** (`tokio-serial`, `nom`/`winnow`, `rusqlite`, `reqwest`) | Đóng gói 1 file `.exe`/binary duy nhất (~10–15MB), chạy 24/7 trên máy trạm PXN cũ không cần cài môi trường Python; parser `ASTM`/`HL7` zero-copy không crash trước khung tin lỗi. |
| **Kiểm thử & CI/CD** | `Pytest + Playwright + lis_simulator` | **`cargo nextest + proptest + Playwright + xn360-lis-sim`** | Kiểm thử song song tốc độ cao, `proptest` fuzzing cho `CALC-001`–`028` & parser `ASTM`/`HL7`, kiểm tra bảo mật chuỗi cung ứng bằng `cargo audit` & `cargo deny` trong `Docker distroless`. |

### 1.4. Cấu trúc Cargo Workspace Đề xuất (`PROPOSED`)
Toàn bộ mã nguồn Backend, Toán học, Báo cáo và Cầu nối thiết bị được tổ chức trong một **Rust Cargo Workspace** duy nhất để chia sẻ chặt chẽ kiểu dữ liệu miền (`domain types`) và loại bỏ lệch chuẩn giữa Server và Edge:

```text
xn360-platform/
├── Cargo.toml                        # Workspace manifest & shared dependency pinning
├── crates/
│   ├── xn360-domain/                 # Entities, Value Objects, Type-State (LAB-01..05, CAPA Lock), WS-BR-001..018, Zero-PII types
│   ├── xn360-calc-engine/            # Cô lập 100%: CALC-001..028 (f64, #![forbid(unsafe_code)], statrs/nalgebra, hỗ trợ target wasm32)
│   ├── xn360-db/                     # SQLx migrations (43 bảng), RLS TenantTx guard, repositories, Audit INSERT-only
│   ├── xn360-reports/                # rust_xlsxwriter, Typst PDF templates, plotters/SVG, SHA-256 verification hash
│   ├── xn360-api/                    # Axum HTTP server (API-001..050), OIDC/RBAC/PII Tower layers, utoipa OpenAPI 3.1
│   ├── xn360-edge-bridge/            # Binary độc lập tại PXN: tokio-serial, TCP, nom ASTM/HL7 parser, SQLite WAL, Sync engine
│   └── xn360-lis-sim/                # Trình giả lập máy xét nghiệm (ASTM/HL7 qua COM ảo & TCP) phục vụ TC-001..096
└── web/                              # Frontend React + TypeScript + Apache ECharts (+ optional WASM binding)
```

### 1.5. Sơ đồ Kiến trúc Tổng thể (Rust Native)

```mermaid
flowchart TB
    subgraph Client["Tầng Giao diện Web-First (React + TypeScript + Apache ECharts + Optional WASM)"]
        WEB["Unified Web App (18 Phân hệ MOD-001..018 + Responsive 3 Breakpoint)"]
    end

    subgraph Security["Cổng Bảo mật & Xác thực Chung (Rustls + Tower Middleware)"]
        GW["HTTPS TLS 1.3 (rustls) + Rate Limit + Zero-PII Guard"]
        AUTH["Unified Login (OIDC / JWT / Argon2: ACC-001 / ACC-002 / ACC-003)"]
    end

    subgraph Core["Tầng Ứng dụng SaaS Multi-Tenant (Rust Workspace: Axum + Tokio)"]
        SAAS["Multi-Tenant Control Plane (LAB-01..05, Lab Switcher, RBAC + CRUD Matrix)"]
        API["REST API Layer (xn360-api: API-001..API-050, utoipa OpenAPI 3.1)"]
        CALC["xn360-calc-engine Cô lập (Pure Rust f64: CALC-001..028)"]
        OPS["QMS & Lab Ops (IQC, MV, EQA, CAPA, 2429-BYT, Equipment/Inventory, Calendar, BI)"]
        RPT["xn360-reports (rust_xlsxwriter + Typst PDF + SHA-256)"]
        AUDIT["Immutable Audit & System Log Service (MOD-018, INSERT-only)"]
    end

    subgraph LabEdge["Cầu nối Tại Phòng Xét Nghiệm (xn360-edge-bridge — Single Static Rust Binary)"]
        BRIDGE["tokio-serial (RS232/COM) & TCP Listener + nom ASTM/HL7 (Strip PII) + SQLite WAL"]
        SYNC["Optional Edge Incremental Sync (Push/Pull Watermark + Ghost Clean)"]
    end

    subgraph Data["Tầng Lưu trữ Cô lập"]
        PG["PostgreSQL (43 Bảng + SQLx TenantTx RLS Guard + WAL/PITR)"]
        OBJ["Object Storage S3 (PDF/Excel, Minh chứng CAPA, Tiêu bản CC BY 4.0)"]
    end

    WEB --> GW --> AUTH
    GW --> API
    API --> SAAS
    API --> CALC
    API --> OPS
    API --> RPT
    API --> AUDIT
    API --> PG
    OPS --> OBJ
    RPT --> OBJ
    AUDIT --> PG
    BRIDGE -->|"HTTPS (rustls) + Ed25519 Signed Device Token"| GW
    SYNC -->|"Delta Push/Pull (API-034..035)"| GW
```

---

## 2. MÔ HÌNH TÀI KHOẢN VÀ PHÂN QUYỀN

Hệ thống sử dụng **mô hình 2 chiều thống nhất**: **03 loại tài khoản chính (`ACC-001`–`ACC-003`)** kết hợp **RBAC 5 vai trò nghiệp vụ** và **phân quyền CRUD chi tiết từng cá nhân**, biểu diễn bằng các `enum` đóng (exhaustive matching) trong `xn360-domain` để trình biên dịch Rust đảm bảo không bỏ sót nhánh kiểm tra quyền.

### 2.1. Bảng phân loại tài khoản

| Mã | Loại tài khoản | Vai trò RBAC chuẩn hóa | Phạm vi quản lý | Cơ chế tùy biến quyền |
| --- | --- | --- | --- | --- |
| **`ACC-001`** | **Super** | `SUPERADMIN` | **Toàn bộ hệ thống / Tất cả Lab** | Toàn quyền hệ thống; chọn Lab qua `Lab Switcher`; mọi thao tác can thiệp Lab ghi dấu `actor_is_super = true`. |
| **`ACC-002`** | **Lab** *(Quản trị Lab)* | `ADMIN` *(đồng thời là thành viên chính của Lab)* | **Chính xác `1` Lab được sở hữu** (`1-to-1`) | Toàn quyền quản trị thông tin, cấu hình, thành viên, phân quyền và nghiệp vụ trong Lab của mình. |
| **`ACC-003`** | **Thành viên Lab** | Vai trò nền (`TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`) | **Chính xác `1` Lab được phân công** | Bộ quyền CRUD chi tiết từng phân hệ (`iam_member_permissions`) + ẩn/hiện menu (`iam_user_menu_settings`) do `ACC-002` thiết lập. |

### 2.2. Tài khoản Super (`ACC-001`)
- **Chức năng & quyền hạn:** Quản trị toàn hệ thống; xem danh sách tất cả Lab; tiếp nhận và **phê duyệt / từ chối / tạm ngưng / mở lại** Lab (`LAB-01`–`05`); quản lý gói thuê bao & hạn mức thương mại hóa; quản trị kho tri thức dùng chung (`MOD-005`–`010`); truy cập & hỗ trợ quản trị xuyên suốt các Lab; xem Nhật ký hệ thống toàn cục.
- **Quy tắc hoạt động:** Sau đăng nhập, Super chọn Lab muốn truy cập từ `Lab Switcher` và có thể chuyển đổi Lab bất kỳ lúc nào; mọi phiên truy cập Lab lưu vết trong `iam_super_lab_sessions` & `sys_auth_sessions_log`.

### 2.3. Tài khoản Lab (`ACC-002`)
- **Chức năng & quyền hạn:** Đăng ký tạo Lab mới (`LAB-01 Pending`); quản trị thông tin và cấu hình riêng của Lab; tạo/sửa/khóa tài khoản thành viên (`ACC-003`); thiết lập vai trò nền, quyền CRUD chi tiết và hiển thị menu cho từng thành viên; sử dụng và quản lý toàn bộ phân hệ nghiệp vụ trong Lab; xem Nhật ký hệ thống thuộc phạm vi Lab của mình.
- **Quy tắc nghiệp vụ:**
  1. Mỗi tài khoản `ACC-002` chỉ quản trị **một Lab duy nhất** (`UNIQUE owner_user_id`).
  2. Mỗi Lab có một tài khoản `ACC-002` chịu trách nhiệm quản trị chính, đồng thời là thành viên (`ADMIN`) của Lab đó.
  3. Lab đăng ký mới phải chờ Super phê duyệt (`LAB-04 Active`) mới được truy cập các phân hệ nghiệp vụ.
  4. Tuyệt đối không truy cập hoặc can thiệp dữ liệu của Lab khác.

**Bảng trạng thái vòng đời đăng ký Lab (`LAB-01`–`LAB-05` — cưỡng chế bằng Rust Type-State Machine):**

| Mã | Trạng thái | Ý nghĩa | Quyền truy cập phân hệ nghiệp vụ |
| --- | --- | --- | --- |
| `LAB-01` | `Pending` | Chờ Super phê duyệt | Chặn (`403 LAB_NOT_ACTIVE`), chỉ hiện trạng thái chờ duyệt |
| `LAB-02` | `Approved` | Đã được phê duyệt (chuyển tiếp khởi tạo) | Hệ thống khởi tạo cấu hình mặc định và kích hoạt sang `LAB-04` |
| `LAB-03` | `Rejected` | Bị từ chối (kèm lý do) | Chặn (`403`), hiển thị lý do từ chối |
| `LAB-04` | `Active` | Đang hoạt động chính thức | Mở đầy đủ các phân hệ theo gói và quyền |
| `LAB-05` | `Suspended` | Tạm ngưng hoạt động | Chặn tức thời mọi phiên `ACC-002`/`ACC-003` (`403`) |

```mermaid
stateDiagram-v2
    [*] --> LAB_01_Pending: ACC-002 Đăng ký Lab (API-036)
    LAB_01_Pending --> LAB_02_Approved: Super Phê duyệt (API-037)
    LAB_01_Pending --> LAB_03_Rejected: Super Từ chối (có lý do)
    LAB_02_Approved --> LAB_04_Active: Khởi tạo cấu hình mặc định
    LAB_04_Active --> LAB_05_Suspended: Super Tạm ngưng
    LAB_05_Suspended --> LAB_04_Active: Super Mở lại hoạt động
```

### 2.4. Tài khoản Thành viên Lab (`ACC-003`)
- **Chức năng & quyền hạn:** Đăng nhập vào hệ thống; sử dụng đúng các phân hệ và thao tác (`view`, `create`, `update`, `delete`, `approve`, `export`) được `ACC-002` cấp trong phạm vi Lab được phân công.
- **Quy tắc nghiệp vụ:** Do `ACC-002` tạo; gắn cứng với `1` Lab duy nhất (không thể tự chuyển sang Lab khác); mỗi thành viên có bộ quyền cá nhân riêng; vai trò `VIEWER` bị khóa chỉ đọc tuyệt đối 2 lớp (UI ẩn toàn bộ nút ghi/duyệt + `Axum` Extractor kiểm tra quyền trả `403 Forbidden`).

---

## 3. MA TRẬN PHÂN QUYỀN & NGUYÊN TẮC CÁCH LY DỮ LIỆU

### 3.1. Bảng ma trận quyền hạn tổng quát

| Chức năng / Nhóm thao tác | `ACC-001` Super | `ACC-002` Lab Admin | `TRUONG_KHOA` | `QA` | `LAB_STAFF` | `VIEWER` |
| --- | --- | --- | --- | --- | --- | --- |
| Quản trị toàn hệ thống & danh sách mọi Lab | Có | Không | Không | Không | Không | Không |
| Đăng ký Lab mới | Không áp dụng | Có *(1 Lab/TK)* | Không | Không | Không | Không |
| Phê duyệt / Từ chối / Tạm ngưng Lab | Có | Không | Không | Không | Không | Không |
| Chuyển đổi giữa các Lab (`Lab Switcher`) | Có *(ghi vết)* | Không | Không | Không | Không | Không |
| Quản lý thông tin & cấu hình Lab | Có thể can thiệp | Lab của mình | Theo quyền | Theo quyền | Không | Không |
| Tạo thành viên & thiết lập quyền CRUD/Menu | Có thể can thiệp | Lab của mình | Không | Không | Không | Không |
| Nhập/sửa IQC, MV, EQA, Kho hóa chất, Lịch | Theo Lab đã chọn | Có | Có | Có | Theo quyền | **Không (Chỉ đọc)** |
| Phê duyệt / Chốt hồ sơ MV & Khóa cứng CAPA | Có thể can thiệp | Có | **Có** | **Có** | Không | Không |
| Quản trị LIS Edge Bridge & Edge Sync Token | Có thể can thiệp | Có | Theo quyền | Không | Không | Không |
| Xem Báo cáo thống kê BI & Xuất báo cáo | Tất cả Lab | Lab của mình | Có | Có | Theo quyền | Chỉ xem *(không xuất QT)* |
| Xem Nhật ký Hệ thống (`MOD-018`, chỉ đọc) | Toàn hệ thống | Lab của mình | Theo quyền | Theo quyền | Không | Không |

*(Quyền thao tác chi tiết từng thành viên `ACC-003` được tinh chỉnh thêm ở mức `view/create/update/delete/approve/export` trên từng phân hệ `MOD-001`–`018` tại bảng `iam_member_permissions`.)*

### 3.2. Nguyên tắc cách ly dữ liệu đa Lab (`Multi-Tenant Isolation` + Rust Type-Safe RLS)
- Mọi bảng dữ liệu nghiệp vụ bắt buộc chứa cột `tenant_id` (`NOT NULL`) và áp dụng chính sách **PostgreSQL Row-Level Security (RLS)** (`NFR-016`).
- **Cưỡng chế mức trình biên dịch (Rust `TenantTx` Guard):** Trong `xn360-db`, các hàm truy vấn nghiệp vụ **không nhận trực tiếp `PgPool`** mà bắt buộc nhận `&mut TenantTx<'_>`. Struct `TenantTx` chỉ được khởi tạo sau khi `Axum` xác thực JWT/Session thành công và tự động thực thi `SELECT set_config('app.current_tenant_id', $1, true)` trong phạm vi transaction. Cơ chế này triệt tiêu lỗi lập trình viên quên lọc `tenant_id` ngay lúc biên dịch.
- Lab A, quản trị Lab A và thành viên Lab A tuyệt đối không thể truy vấn, sửa đổi hay làm ảnh hưởng dữ liệu và cấu hình của Lab B (`0` rò rỉ IDOR — kiểm chứng bởi `TC-083`).
- Chỉ `ACC-001` (Super) được phép chuyển ngữ cảnh sang Lab khác thông qua phiên `iam_super_lab_sessions` có ghi vết kiểm toán bất biến.

---

## 4. CẤU TRÚC VÀ QUY TRÌNH ĐĂNG NHẬP

### 4.1. Cổng đăng nhập chung (`Unified Login Portal`)
Toàn bộ 3 loại tài khoản dùng chung một trang đăng nhập duy nhất; hệ thống tự động nhận diện loại tài khoản (`ACC-001`/`002`/`003`), trạng thái Lab và quyền truy cập sau khi xác thực thành công (`API-001`).

### 4.2. Luồng đăng nhập theo loại tài khoản
1. **Tài khoản `ACC-001` (Super):** Đăng nhập $\rightarrow$ Xác thực $\rightarrow$ Nhận diện `ACC-001` $\rightarrow$ Hiển thị **Cổng Quản trị Toàn hệ thống & Danh sách Lab (`Lab Switcher`)** $\rightarrow$ Super chọn Lab muốn truy cập $\rightarrow$ Chuyển vào giao diện Lab đó (hiển thị banner rõ tên Lab đang làm việc, hỗ trợ chuyển Lab bất kỳ lúc nào qua `API-038`).
2. **Tài khoản `ACC-002` (Lab Admin):** Đăng nhập $\rightarrow$ Xác thực $\rightarrow$ Tự xác định Lab duy nhất gắn với tài khoản $\rightarrow$ Kiểm tra trạng thái Lab (`LAB-04 Active` vào thẳng `MOD-001` Trang chính của Lab; nếu `LAB-01`/`03`/`05` hiển thị màn hình thông báo trạng thái). Không yêu cầu chọn Lab.
3. **Tài khoản `ACC-003` (Thành viên Lab):** Đăng nhập $\rightarrow$ Xác thực $\rightarrow$ Tự xác định Lab được phân công $\rightarrow$ Kiểm tra đồng thời `Lab = LAB-04` và tài khoản đang hoạt động $\rightarrow$ Vào thẳng `MOD-001` Trang chính của Lab và chỉ hiển thị các phân hệ/nút chức năng theo bộ quyền cá nhân. Cấm chuyển Lab.

### 4.3. Bảng tổng hợp điều hướng & giao diện đáp ứng

| Loại tài khoản | Xác định Lab | Điều hướng sau đăng nhập | Tùy biến giao diện |
| --- | --- | --- | --- |
| `ACC-001` (Super) | Người dùng chọn (`Lab Switcher`) | Màn hình danh sách Lab $\rightarrow$ Lab được chọn | Đủ 18 phân hệ + Thanh chuyển Lab |
| `ACC-002` (Lab) | Hệ thống tự động xác định | Thẳng Trang chính Lab quản trị | Đủ phân hệ theo gói Lab |
| `ACC-003` (Thành viên) | Hệ thống tự động xác định | Thẳng Trang chính Lab phân công | Lọc theo `iam_member_permissions` & `iam_user_menu_settings` |

- **Responsive 3 Breakpoint:** Desktop ($\ge 1024\text{px}$: Sidebar dọc trái + Bento/Workspace rộng), Tablet ($768\text{--}1023\text{px}$: thanh điều hướng thu gọn/Bottom Bar + lưới 2 cột), Mobile ($\le 767\text{px}$: bố cục 1 cột + cuộn ngang an toàn cho biểu đồ/bảng số liệu).

---

## 5. CẤU TRÚC KHUNG WEBSITE — ĐẦY ĐỦ 18 PHÂN HỆ (`MOD-001`–`MOD-018`)

### 5.1. Danh mục Tổng quan 18 Phân hệ Thống nhất

| STT | Mã phân hệ | Nhóm menu | Tên phân hệ (`Unified v2.0-RS`) | Nguồn hợp nhất |
| --- | --- | --- | --- | --- |
| 01 | `MOD-001` | Tổng quan | **Trang chính & Dashboard Lab** | `XN360` + `QCLab` + `web-SPEC #01` |
| 02 | `MOD-002` | Quản lý Chất lượng | **Xác nhận Phương pháp (8 chuẩn CLSI/ISO)** *(độc lập)* | `XN360` + `QCLab` + `web-SPEC #04` |
| 03 | `MOD-003` | Nội – Ngoại Kiểm | **Nội kiểm IQC Nâng cao** | `XN360` + `QCLab` + `web-SPEC #03` |
| 04 | `MOD-011` | Nội – Ngoại Kiểm | **Ngoại kiểm EQA (`ISO 13528`)** | `QCLab` + `web-SPEC #03` |
| 05 | `MOD-004` | Quản lý Chất lượng | **2429-BYT, ISO 15189 & Quản lý Quy trình (SOP)** *(độc lập)* | `XN360` + `web-SPEC #02 & #10` |
| 06 | `MOD-012` | Quản lý Chất lượng | **Quản lý Sự cố & CAPA (`ISO 15189`)** | `QCLab` + `web-SPEC #08` |
| 07 | `MOD-014` | Vận hành Lab | **Thiết bị & Vật tư Hóa chất** | `web-SPEC #05` + `QCLab Expiry` |
| 08 | `MOD-015` | Vận hành Lab | **Lịch Sự kiện & Trung tâm Cảnh báo (6 nguồn)** | `web-SPEC #06` + `QCLab Alerts` |
| 09 | `MOD-016` | Vận hành Lab | **Báo cáo & Thống kê Tổng hợp (`BI`)** | `web-SPEC #07` + `QCLab Reports` |
| 10 | `MOD-013` | Tích hợp & Kỹ thuật | **Cầu nối Thiết bị LIS (`ASTM/HL7`) & Edge Offline Sync** | `QCLab` (`RL-025`) |
| 11 | `MOD-005` | Thư viện & Tri thức | **Tiêu bản Hình thái (`CC BY 4.0` + Luyện đọc)** | `XN360` + `web-SPEC #09` |
| 12 | `MOD-006` | Thư viện & Tri thức | **Thư viện Xét nghiệm Lâm sàng** | `XN360` + `web-SPEC #09` |
| 13 | `MOD-007` | Thư viện & Tri thức | **Mô phỏng 3D Nguyên lý Xét nghiệm** | `XN360` + `web-SPEC #09` |
| 14 | `MOD-008` | Thư viện & Tri thức | **Văn bản Pháp quy & Hành chính nội bộ Lab** | `XN360` + `web-SPEC #11` |
| 15 | `MOD-009` | Thư viện & Tri thức | **Tin tức, Sự kiện & Thông báo nội bộ Lab** | `XN360` + `web-SPEC #12` |
| 16 | `MOD-010` | Thư viện & Tri thức | **Bài viết Chuyên môn & Tài liệu Dùng chung** | `XN360` + `web-SPEC #09` |
| 17 | `MOD-017` | Quản trị Hệ thống | **Quản trị Hệ thống, Multi-Tenant Đa Lab & Phân quyền** | `web-SPEC #13` + `QCLab RBAC` |
| 18 | `MOD-018` | Quản trị Hệ thống | **Nhật ký Hệ thống & Kiểm toán (`System Audit UI`)** | `web-SPEC #14` + `QCLab Audit` |

### 5.2. Đặc tả Chức năng Chi tiết từng Phân hệ

1. **`MOD-001` — Trang chính & Dashboard Lab:** Hiển thị tổng quan hoạt động Lab theo quyền tài khoản (tỷ lệ đạt IQC trong ngày/tháng, tình trạng Hard-Lock, hạn EQA, thiết bị sắp đến hạn hiệu chuẩn, lô hóa chất sắp hết hạn, tiến độ CAPA/2429); thanh **Tiếp tục làm việc**; **Trung tâm Cảnh báo 6 nguồn** trên Header; lưới Bento điều hướng nhanh; feed Văn bản/Tin tức/Bài viết & video hướng dẫn.
2. **`MOD-002` — Xác nhận Phương pháp (`Độc lập cấu trúc — WS-BR-015..018`):** Nghiệp vụ kỹ thuật chuyên sâu đánh giá và xác nhận phương pháp xét nghiệm (không phải xác nhận hành chính). Bao phủ đầy đủ **8 tiêu chuẩn CLSI/ISO (`CALC-009`–`CALC-022`)** thực thi bằng `xn360-calc-engine`: `CLSI EP15-A3` (độ chụm ANOVA, UVL, ngoại lai Grubbs/Dixon/ESD chỉ cảnh báo, độ đúng 6 kịch bản TV), `ISO/TS 20914` (Độ không đảm bảo đo MU), `CLSI EP06` (Độ tuyến tính), `CLSI EP28` (Khoảng tham chiếu), `CLSI EP17` (LoB/LoD/LoQ), `CLSI EP12` (Định tính), `CLSI EP09` (So sánh phương pháp `Passing-Bablok` & `Deming`), `CLSI EP26/EP31` (Đánh giá lô mới). Hỗ trợ chốt hồ sơ bất biến + sinh mã kiểm tra + liên kết chéo 2 chiều sang `MOD-003`/`011` và đính kèm làm minh chứng `MOD-004`.
3. **`MOD-003` — Nội kiểm IQC Nâng cao (`Nhóm Nội – Ngoại Kiểm`):** Quy trình 5 bước `CLSI C24` (`Danh mục & Lô chuẩn` $\rightarrow$ `Khoảng kiểm soát theo ngày hiệu lực` $\rightarrow$ `Nhập KQ tay/Excel/LIS` $\rightarrow$ `Biểu đồ Levey-Jennings / SDI & Westgard` $\rightarrow$ `Tổng hợp Thống kê & Six Sigma`), nâng cấp toàn diện với:
   - Cây danh mục 4 cấp, quản lý **`Closed Expiry` / `Open Expiry`** kèm banner cảnh báo 3 màu ($> 30\text{d}$ Xanh / $1\text{--}30\text{d}$ Vàng / $\le 0\text{d}$ Đỏ).
   - **Lập lịch chạy IQC (`iqc_schedules`)** & cơ chế **Khóa cứng (`Hard-Lock`)** cảnh báo/chặn trả kết quả bệnh nhân khi chưa hoàn tất IQC đạt chuẩn (`API-025`).
   - Động cơ **12 quy tắc Westgard** ($1_{2s}$–$12_{\bar{x}}$) + **`7T`** + **Across-Level ($R_{4s}$/$2_{2s}$ liên mức)** + **Chọn quy tắc động theo Six Sigma** (`CALC-023`–`024`).
   - **Tabular `CUSUM` ($k = 0.5, h = 2.7$)**, **Biểu đồ `Youden Plot`**, **Biểu đồ `OPSpecs`** (`CALC-025`–`026`) dựng bằng `Apache ECharts` và xuất Sổ Nội kiểm tháng `Excel` (`rust_xlsxwriter` nhúng đồ thị L-J) & `PDF` (`typst`).
4. **`MOD-011` — Ngoại kiểm EQA (`ISO 13528` — `Nhóm Nội – Ngoại Kiểm`):** Quản lý chương trình & nhà cung cấp ngoại kiểm (`RIQAS`, `CAP`, Trung tâm Kiểm chuẩn), vòng đời đợt mẫu (nhận mẫu, hạn nộp, ngày công bố), tự động tính **`Z-score/SDI`**, **`%Bias`** và điểm **$E_n$** (`CALC-027`–`028`), phân loại `PASS`/`WARNING`/`FAIL`, biểu đồ xu hướng `Z-score` đa đợt, cảnh báo hạn nộp (`MOD-015`) và tạo nhanh hồ sơ CAPA (`MOD-012`) khi $|Z| \ge 3.0$ hoặc $|E_n| > 1.0$.
5. **`MOD-004` — 2429-BYT, ISO 15189 & Quản lý Quy trình SOP (`Độc lập cấu trúc — WS-BR-018`):**
   - Kho khung chuẩn ISO 15189:2022 (`3` ST + `31` quy trình quản lý/kỹ thuật, `Tra điều khoản`, danh mục tham số/biểu mẫu `PL-03`) và ma trận **169 tiêu chí QĐ 2429-BYT** (12 chương, 268 điểm, 33 bắt buộc).
   - **Công cụ Tự đánh giá & Theo dõi Thực hiện QĐ 2429-BYT theo từng Lab (`qms_2429_assessments`, `API-048`):** chấm điểm `Đạt` / `Đạt một phần (1/2)` / `Không đạt`, tự kiểm tra tiêu chí bắt buộc `(*)`/`(***)`, đính kèm bằng chứng liên kết lỏng từ `MOD-002`/`003`/`011`/`012`, tạo nhanh CAPA cho tiêu chí không đạt và quản lý phiên bản quy trình SOP nội bộ Lab.
6. **`MOD-012` — Quản lý Sự cố & CAPA (`ISO 15189`):** Vòng đời khép kín 4 pha / 7 bước: (1) Ghi nhận sự cố từ 5 nguồn (`IQC`, `EQA`, `AUDIT_2429`, `EQUIPMENT`, `MANUAL`) + phân loại rủi ro 4 mức (`Low`/`Medium`/`High`/`Critical`), (2) Phân tích nguyên nhân gốc rễ **`5M`** (`Man`, `Machine`, `Material`, `Method`, `Milieu`), (3) Đề xuất & theo dõi Khắc phục tức thời (`Correction`) và Hành động phòng ngừa (`Corrective Action`), (4) Đánh giá hiệu lực, đính kèm minh chứng, ký duyệt điện tử và **Khóa cứng bất biến (`Lock CAPA` + SHA-256 hash bằng crate `sha2`)**.
7. **`MOD-014` — Thiết bị & Vật tư Hóa chất:** Quản lý danh mục & lý lịch thiết bị (`ACTIVE`/`MAINTENANCE`/`BROKEN`/`RETIRED`), nhật ký bảo trì/hiệu chuẩn/sửa chữa kèm chứng nhận và tự đẩy hạn kế tiếp sang `MOD-015`; quản lý danh mục hóa chất, thuốc thử, vật tư tiêu hao theo lô (`inv_stock_lots`: `closed_expiry_date`, `open_expiry_date`, tồn kho, ngưỡng tối thiểu `min_stock_qty`) và sổ giao dịch kho bất biến (`IN`/`OUT`/`OPEN_VIAL`/`DISCARD`/`ADJUST`).
8. **`MOD-015` — Lịch Sự kiện & Trung tâm Cảnh báo (6 nguồn):** Giao diện `Calendar View` (Tháng/Tuần/Ngày/Danh sách) tự động hợp nhất lịch chạy IQC, hạn nộp EQA, hạn hiệu chuẩn/bảo trì thiết bị, hạn hành động CAPA, hạn rà soát 2429/SOP và sự kiện nội bộ Lab (`cal_events`), đi kèm **Trung tâm Cảnh báo 6 nguồn** (Westgard/Hard-Lock, HSD lô QC & hóa chất, tồn kho thấp, bảo trì/hiệu chuẩn thiết bị, hạn nộp EQA, CAPA/2429 quá hạn) kích hoạt nền bởi Tokio background scheduler.
9. **`MOD-016` — Báo cáo & Thống kê Tổng hợp (`BI`):** Tổng hợp chỉ số vận hành liên phân hệ (`IQC/Sigma`, `EQA`, `MV`, `2429-BYT`, `CAPA`, `Thiết bị/Hóa chất`) lọc theo thời gian/khoa phòng/thiết bị/danh mục, trực quan hóa bằng `Apache ECharts`, xuất báo cáo định kỳ `Excel (.xlsx)` & `PDF (.pdf)` bằng `xn360-reports` kèm metadata tên Lab & mã băm SHA-256 (`rpt_saved_reports`).
10. **`MOD-013` — Cầu nối Thiết bị LIS (`ASTM/HL7`) & Optional Edge Offline Sync:** Dịch vụ `xn360-edge-bridge` biên dịch tĩnh bằng Rust chạy tại PXN (Windows Service / Linux `systemd`), đọc cổng nối tiếp `RS232/COM` (`tokio-serial`) & `TCP/IP`, lưu hộp đen cục bộ SQLite WAL chống mất gói tin, cắt sạch phân đoạn PII bệnh nhân (`P`) bằng parser `nom`/`winnow`, đẩy HTTPS (`rustls`) kèm `Ed25519 Signed Edge Device Token` lên `API-032`, giải mã `ASTM E1394`/`HL7 v2.x`, ánh xạ qua `lis_device_test_maps` $\rightarrow$ tự động tạo lượt chạy IQC và đánh giá Westgard trong $< 2\text{s}$. Hỗ trợ **Optional Edge Incremental Sync** (`API-034`–`035`: Push theo `sync_flag`, Pull theo Watermark + **Ghost Cleaning** `is_deleted = 1`).
11. **`MOD-005` — Tiêu bản Hình thái:** Kho tiêu bản nguồn mở đa giấy phép (`CC BY 4.0`, `CDC PHIL`, `CC0`, `CC BY-SA` có ghi công đầy đủ) theo 4 chuyên ngành (Huyết học, Vi khuẩn, Cặn nước tiểu, Kí sinh trùng), lớp chú thích mũi tên, Lightbox đóng được bằng phím `Escape` và chế độ **Luyện đọc** (20 ảnh/phiên).
12. **`MOD-006` — Thư viện Xét nghiệm Lâm sàng:** Kho tra cứu xét nghiệm theo 6 chuyên ngành & nhóm bệnh học, tìm kiếm nhanh theo từ khóa/viết tắt, hỗ trợ mẫu chi tiết đầy đủ & mẫu rút gọn kèm miễn trừ chuyên môn (`CLSI EP28`).
13. **`MOD-007` — Mô phỏng 3D Nguyên lý Xét nghiệm:** Học liệu tương tác nguyên lý đo quang & miễn dịch hóa phát quang (ECLIA) nhiều bước kèm kịch bản mẫu/lỗi nhiễu (xếp ở cuối Pha 6C nếu được phê duyệt đầu tư asset 3D).
14. **`MOD-008` — Văn bản Pháp quy & Hành chính Nội bộ:** Phân tách 2 không gian rõ ràng: (a) Văn bản pháp quy ngành Y tế dùng chung toàn hệ thống (lọc 5 tình trạng hiệu lực + `THAY THẾ / SỬA ĐỔI`, Super quản trị) và (b) Văn bản hành chính nội bộ riêng của từng Lab (cách ly theo `tenant_id`).
15. **`MOD-009` — Tin tức, Sự kiện & Thông báo Nội bộ:** Hiển thị nhất quán tin tức/sự kiện chuyên ngành toàn hệ thống + bảng thông báo nội bộ riêng theo từng Lab.
16. **`MOD-010` — Bài viết Chuyên môn & Tài liệu Dùng chung:** Bài viết chuyên sâu có lọc chuyên mục, mục lục gập/mở và kho tài nguyên chia sẻ.
17. **`MOD-017` — Quản trị Hệ thống, Multi-Tenant Đa Lab & Phân quyền:**
    - *Phạm vi `ACC-001` (Super):* Quản lý danh sách toàn bộ Lab, duyệt/từ chối/tạm ngưng Lab (`LAB-01`–`05`), quản lý gói thương mại hóa & hạn mức, `Lab Switcher`, cấu hình nền tảng.
    - *Phạm vi `ACC-002` (Lab Admin):* Quản lý hồ sơ & cấu hình riêng Lab (`config_json`), quản lý thành viên `ACC-003`, thiết lập vai trò nền + ma trận quyền CRUD từng phân hệ (`iam_member_permissions`) + hiển thị menu (`iam_user_menu_settings`) + quản lý Edge Device Token.
18. **`MOD-018` — Nhật ký Hệ thống & Kiểm toán (`System Audit UI`):** Màn hình tra cứu, lọc đa tiêu chí và xem diff `before_json`/`after_json` cho mọi sự kiện: đăng nhập/đăng xuất/đăng nhập sai/từ chối quyền (`sys_auth_sessions_log`), thao tác người dùng, thay đổi dữ liệu/cấu hình/phân quyền (`audit_events`), và **minh bạch mọi phiên can thiệp của `Super`** (`actor_is_super = true`). Cấm tuyệt đối xóa/sửa nhật ký ở mọi vai trò; hỗ trợ xuất biên bản kiểm toán `CSV`/`PDF` kèm SHA-256.

### 5.3. Liên kết Chéo Độc lập giữa 3 Phân hệ Kỹ thuật Cốt lõi (`ADR-016`)

```mermaid
flowchart LR
    M02["MOD-002: Xác nhận PP\n(Độc lập — 8 chuẩn CLSI/ISO)"]
    M03["MOD-003 + MOD-011:\nNội – Ngoại Kiểm (IQC & EQA)"]
    M04["MOD-004: 2429-BYT &\nISO 15189 (Độc lập)"]
    M12["MOD-012: CAPA 5M"]
    M14["MOD-014: Thiết bị & Kho"]

    M14 -->|"Thiết bị & Lô HSD"| M03
    M03 <-->|"Kéo dữ liệu độ lặp/MU/Bias (không gộp bảng)"| M02
    M02 -->|"Đính kèm mã hồ sơ minh chứng"| M04
    M03 -->|"Đính kèm báo cáo IQC/EQA"| M04
    M03 -->|"Lỗi REJECTION / |Z|>=3"| M12
    M04 -->|"Tiêu chí không đạt"| M12
    M12 -->|"Hồ sơ CAPA đã khóa"| M04
```

---

## 6. KIẾN TRÚC DỮ LIỆU, TÍCH HỢP LIS & THƯƠNG MẠI HÓA

### 6.1. Tóm tắt Lược đồ Cơ sở Dữ liệu (`43` bảng `PostgreSQL` + `RLS` + `SQLx`)
*(Chi tiết từng cột, khóa ngoại và chỉ mục giữ nguyên đồng bộ với `05_Data_Architecture/DATA_ENTITY_CATALOG.md`; quản lý version schema bằng `sqlx migrate`.)*
- **Nhóm 1 — IQC Lõi (`14` bảng `#1`–`#14`):** `tenants`, `audit_events`, `iqc_labs`, `iqc_analytes`, `iqc_instruments`, `iqc_methods`, `iqc_qc_lots` (tách `closed_expiry_date`/`open_expiry_date`), `iqc_chains`, `iqc_control_limits`, `iqc_runs`, `iqc_measurements`, `iqc_westgard_configs`, `iqc_violations`, `iqc_sigma_snapshots`.
- **Nhóm 2 — Xác nhận Phương pháp (`5` bảng `#15`–`#19`):** `mv_dossiers`, `mv_studies`, `mv_level_matrices`, `mv_result_snapshots`, `mv_verification_codes`.
- **Nhóm 3 — QCLab Merge (`12` bảng `#20`–`#31`):** `iam_users`, `iam_user_menu_settings`, `iqc_schedules`, `eqa_programs`, `eqa_rounds`, `eqa_results`, `capa_incidents`, `capa_actions`, `lis_device_messages`, `lis_device_test_maps`, `system_alerts`, `edge_sync_states`.
- **Nhóm 4 — Multi-Tenant SaaS & Vận hành Lab (`12` bảng `#32`–`#43`):** `saas_tenants`, `iam_member_permissions`, `iam_super_lab_sessions`, `inv_equipment_registry`, `inv_equipment_maintenance_logs`, `inv_reagents_consumables`, `inv_stock_lots`, `inv_stock_transactions`, `cal_events`, `qms_2429_assessments`, `rpt_saved_reports`, `sys_auth_sessions_log`.

### 6.2. Tích hợp Máy Xét nghiệm & Chế độ Ngoại tuyến (`MOD-013` — Rust Edge Binary)
- `xn360-edge-bridge` là tiến trình Rust bất đồng bộ (`Tokio`), hoạt động độc lập hoàn toàn với trình duyệt và không cần phụ thuộc runtime ngoài để đọc `RS232/COM` (`tokio-serial`) & `TCP/IP` 24/7.
- Parser giao thức `ASTM E1394` & `HL7 v2.x` xây dựng bằng `nom`/`winnow` đảm bảo an toàn bộ nhớ tuyệt đối trước gói tin hỏng, tự động cắt bỏ phân đoạn `P` (PII bệnh nhân) ngay tại nguồn trước khi ghi vào hộp đen `SQLite WAL` (`connect_timeout` $\le 5\text{s}$, zero message loss) và tự đẩy lại khi có kết nối mạng.
- Chế độ **Optional Edge Offline Sync** sử dụng `UUID v4` (`uuid` crate), khóa lạc quan `version`, Push theo `sync_flag`, Pull theo Watermark `updated_at_utc > last_pull_time` và **Ghost Cleaning** (`is_deleted = 1`).

### 6.3. Khả năng Mở rộng Thương mại hóa (`ADR-013`, `ADR-015`)
- Thay thế hoàn toàn cơ chế khóa phần cứng Desktop HWID bằng **Multi-Tenant Web Subscription** (`subscription_plan`, `quota_json` trên `saas_tenants`) + **Ed25519 Signed Edge Bridge Device Token** có khả năng quay vòng và thu hồi tức thời.

---

## 7. QUY TẮC NGHIỆP VỤ CỐT LÕI & CHỈ SỐ ĐẶC TẢ TOÀN HỆ THỐNG

### 7.1. 18 Quy tắc Nghiệp vụ Multi-Tenant & Cấu trúc (`WS-BR-001`–`WS-BR-018` — `USER_SPECIFIED`)

| Mã quy tắc | Nội dung quy tắc |
| --- | --- |
| `WS-BR-001` | Hệ thống có 03 loại tài khoản chính (`Super`, `Lab`, `Thành viên Lab`) |
| `WS-BR-002` | Super là tài khoản có quyền quản trị cao nhất toàn hệ thống |
| `WS-BR-003` | Một tài khoản Lab chỉ được quản trị chính xác một Lab (`1-to-1`) |
| `WS-BR-004` | Lab đăng ký mới phải ở `LAB-01 (Pending)` và được Super phê duyệt |
| `WS-BR-005` | Tài khoản Lab đồng thời là Admin điều hành và là thành viên của Lab đó |
| `WS-BR-006` | Thành viên Lab được tạo và quản lý bởi tài khoản Lab |
| `WS-BR-007` | Thành viên Lab chỉ thuộc một Lab được phân công, không tự chuyển Lab |
| `WS-BR-008` | Quyền chi tiết của từng thành viên do tài khoản Lab thiết lập |
| `WS-BR-009` | Các Lab hoạt động độc lập, thay đổi cấu hình không ảnh hưởng lẫn nhau |
| `WS-BR-010` | Dữ liệu giữa các Lab phải được cách ly tuyệt đối (`PostgreSQL RLS`) |
| `WS-BR-011` | Super có thể lựa chọn và chuyển đổi Lab sau khi đăng nhập (`Lab Switcher`) |
| `WS-BR-012` | Tài khoản Lab và Thành viên được tự động chuyển thẳng đến Lab tương ứng |
| `WS-BR-013` | Các phân hệ nghiệp vụ dùng khung cấu trúc chung, dữ liệu và cấu hình riêng |
| `WS-BR-014` | Kiến trúc phải hỗ trợ mở rộng thương mại hóa đa khách hàng |
| `WS-BR-015` | Xác nhận (`MOD-002`) là phân hệ nghiệp vụ kỹ thuật chuyên sâu về QLCL xét nghiệm |
| `WS-BR-016` | Xác nhận có mối liên hệ nghiệp vụ với Nội – Ngoại Kiểm (`MOD-003`/`011`) |
| `WS-BR-017` | Xác nhận có mối liên hệ nghiệp vụ với `2429-BYT` (`MOD-004`) |
| `WS-BR-018` | Xác nhận, Nội – Ngoại Kiểm và `2429-BYT` phải giữ độc lập về cấu trúc chức năng |

### 7.2. Tổng hợp Quy mô Đặc tả Kỹ thuật Toàn hệ thống

| Hạng mục | Phạm vi Mã ID | Số lượng | Thành phần thực thi Rust / Tài liệu chi tiết |
| --- | --- | --- | --- |
| Phân hệ Thống nhất | `MOD-001`–`MOD-018` | **`18`** | `02_Requirements/UNIFIED_MASTER_SPECIFICATION_V2.md` |
| Yêu cầu Chức năng | `FR-001`–`FR-065` | **`65`** | `xn360-domain` + `xn360-api` (`IQC_MVP`, `MV_EP15`, `QCLAB_MERGED`, `UNIFIED_MASTER_V2`) |
| Yêu cầu Phi chức năng | `NFR-001`–`NFR-020` | **`20`** | `rustls`, `TenantTx RLS`, `#![forbid(unsafe_code)]`, `cargo audit` |
| Đặc tả Toán học & Test Vector | `CALC-001`–`028` (`TV-001`–`028`) | **`28`** | Crate `xn360-calc-engine` (`f64`, `statrs`, `nalgebra`, `proptest`) |
| Hợp đồng REST API | `API-001`–`API-050` | **`50`** | Crate `xn360-api` (`Axum` + `utoipa` OpenAPI 3.1) |
| Quyết định Kiến trúc | `ADR-001`–`ADR-016` (`PROPOSED`) | **`16`** | `08_Technical_Architecture/INDEPENDENT_ARCHITECTURE.md` *(cập nhật phụ lục Rust ADR)* |
| Lược đồ Bảng `PostgreSQL` | Bảng `#1`–`#43` (+ RLS) | **`43`** | Crate `xn360-db` (`SQLx` migrations & compile-time query checks) |
| Kịch bản Kiểm thử Cô lập | `TC-001`–`TC-096` | **`96`** | `cargo nextest` + `Playwright` + `xn360-lis-sim` |

---

## 8. LỘ TRÌNH TRIỂN KHAI PHÂN KỲ & CỔNG QUẢN TRỊ

1. **Cổng Phê duyệt trước `GĐ 6` (Bắt buộc trước khi khởi tạo Cargo Workspace `crates/`):** Chốt chính thức `Q-006` (xác nhận mô hình phân quyền `Unified v2.0`), `Q-008`/`Q-009` (chính sách migration & thời hạn lưu trữ log/hồ sơ ISO), phê duyệt cập nhật `ADR-001`–`016` sang ngăn xếp Rust (`Q-013`) và phê duyệt khởi tạo kho mã nguồn.
2. **Pha 6A (Nền tảng SaaS Multi-Tenant + `MOD-003` IQC Nâng cao — MVP 1+):** Khởi tạo Workspace (`xn360-domain`, `xn360-db`, `xn360-calc-engine`, `xn360-api`, `xn360-reports`); hoàn thiện cổng đăng nhập 3 tầng (`ACC-001`/`002`/`003`), `Lab Switcher`, vòng đời `LAB-01`–`05`, `SQLx TenantTx` + `PostgreSQL RLS`, RBAC 5 vai trò + `iam_member_permissions`, Audit JSON + `MOD-003` IQC đầy đủ (`CLSI C24`, 12 quy tắc + `7T`/Across-Level/Sigma Dynamic/`CUSUM`/`Youden`/`OPSpecs`/Hard-Lock/Expiry 3 màu/`rust_xlsxwriter`-`typst`).
3. **Pha 6B (MVP 2 + QMS & Vận hành Lab):** Hoàn thiện `CALC-009`–`022` & `CALC-027`–`028` trong `xn360-calc-engine` cho `MOD-002` Xác nhận PP 8 chuẩn CLSI/ISO và `MOD-011` Ngoại kiểm EQA `ISO 13528`; triển khai `MOD-012` CAPA 4 pha `5M` khóa cứng Type-State + `MOD-014` Thiết bị & Vật tư Hóa chất.
4. **Pha 6B+ (Tích hợp Thiết bị, Lịch & Cảnh báo):** Biên dịch & đóng gói `xn360-edge-bridge` (`MOD-013`: Static Binary Windows/Linux cho `RS232/TCP ASTM/HL7` lọc PII & Optional Edge Offline Sync) + `MOD-015` Lịch sự kiện tổng hợp & Trung tâm Cảnh báo 6 nguồn.
5. **Pha 6C (2429-BYT, Báo cáo BI, Nhật ký UI & Kho Tri thức):** `MOD-004` Tự đánh giá QĐ 2429-BYT & liên kết chéo độc lập (`ADR-016`), `MOD-016` Báo cáo Thống kê BI, `MOD-018` Nhật ký Hệ thống UI, cùng `MOD-005`–`010` (kho tri thức dùng chung + văn bản/tin tức nội bộ Lab).
6. **GĐ 7–8 (Kiểm thử Cô lập & Nghiệm thu):** Chạy toàn bộ `TC-001`–`096` (`cargo nextest + proptest + Playwright + xn360-lis-sim`), kiểm toán bảo mật (`cargo clippy -D warnings`, `cargo audit`, `cargo deny`), đối chiếu `CALC-001`–`028` với chuẩn gốc CLSI/ISO/Westgard và diễn tập **Restore Drill 5 chiều**.

---

## 9. QUY ƯỚC PHÂN LOẠI BẰNG CHỨNG

Mọi nội dung trong hệ thống tài liệu tuân thủ chặt chẽ hệ nhãn phân loại bằng chứng:
- **`USER_SPECIFIED`:** Yêu cầu nghiệp vụ do chủ dự án cung cấp (mô hình Multi-Tenant, `ACC-001`–`003`, `LAB-01`–`05`, `WS-BR-001`–`018` từ `web-SPEC v1.1` và yêu cầu chuyển đổi kiến trúc sang Rust).
- **`OBSERVED`:** Hiện trạng đã quan sát trực tiếp trên website XN360 (`EV-001`–`EV-011`, `RL-022`–`024`, chiến dịch khảo sát `CLOSED`).
- **`VERIFIED`:** Chỉ gắn khi đã kiểm chứng độc lập bằng bằng chứng đối chiếu hoặc test vector vượt chuẩn (`TV-001`–`028` qua `cargo nextest`).
- **`TO-BE` / `PROPOSED`:** Đặc tả kiến trúc Rust Workspace, API, CSDL, thuật toán và phân hệ mở rộng cho hệ thống tái xây dựng độc lập.
- **`INFERRED` / `UNKNOWN` / `ACCESS_RESTRICTED`:** Giữ nguyên trung thực tại hồ sơ khảo sát `01_Research/`; tuyệt đối không tự chuyển `USER_SPECIFIED` hoặc `TO-BE` thành `OBSERVED`/`VERIFIED`.

---

## 10. NGUYÊN TẮC CẬP NHẬT & QUẢN TRỊ TÀI LIỆU

1. Duy trì `docs/WEB_SPEC_RUST.md` là tài liệu đặc tả cấu trúc website chuẩn hóa ở cấp tổng thể (`Unified v2.0-RS`).
2. Mọi bổ sung chức năng con phải gắn đúng mã phân hệ `MOD-001`–`018` và nối tiếp hệ mã ổn định (`FR`/`NFR`/`CALC`/`API`/`ADR`/`TC`).
3. Không tự suy diễn chức năng chưa khảo sát thành hiện trạng `AS-IS`; luôn phân tách rõ `AS-IS` vs `TO-BE`.
4. Mỗi chức năng khi đi vào triển khai phải đủ mô tả, đầu vào, đầu ra, trạng thái, quyền truy cập và quy tắc nghiệp vụ.
5. Không làm sai lệch các yêu cầu nghiệp vụ cốt lõi (`WS-BR-001`–`018`) do chủ dự án cung cấp.
6. Mọi thay đổi kiến trúc (bao gồm chuyển đổi sang ngăn xếp Rust và cập nhật `ADR-001`–`016`) phải giữ lịch sử theo nguyên tắc Append-Only trong `RESEARCH_LOG.md` và `PROJECT_STATUS.md`.
7. Giữ nguyên tính đồng bộ 1-1 với bộ đặc tả chi tiết trong các thư mục `02_Requirements/`, `05_Data_Architecture/`, `06_API_Analysis/`, `08_Technical_Architecture/`, `09_Testing/` và `10_Rebuild_Plan/`.

---
*KẾT THÚC TÀI LIỆU — `docs/WEB_SPEC_RUST.md` (`XN360 Unified Platform v2.0-RS` — Rust Native Edition)*