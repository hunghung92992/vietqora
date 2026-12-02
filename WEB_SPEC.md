# TÀI LIỆU ĐẶC TẢ KỸ THUẬT & THIẾT KẾ HỆ THỐNG TỔNG HỢP HOÀN CHỈNH (MASTER SPECIFICATION)
## VIETQORA UNIFIED PLATFORM (`v3.0-RS` — RUST NATIVE EDITION)

- **Tên repo / Thương hiệu:** **`vietqora`** (**VietQora** — Nền tảng Quản lý Chất lượng Phòng Xét nghiệm Hợp nhất)
- **Phiên bản tài liệu:** `3.0-RS` *(Master All-in-One — Hợp nhất 100% Kiến trúc Rust Native, CSDL PostgreSQL RLS, Hợp đồng API, Design System và Đặc tả chi tiết kèm Wireframe của toàn bộ hệ thống)*
- **Ngăn xếp công nghệ:** **Rust Native Full-Stack Backend** (`Axum`, `Tokio`, `SQLx`, `vietqora-calc-engine`, `typst`, `rust_xlsxwriter`, `vietqora-edge-bridge`) + **Hạ tầng Supabase Hybrid** (`PostgreSQL 16/17 RLS` + `Supabase Auth` kết hợp lớp nghiệp vụ xác thực trong `vietqora-api` + `Supabase Storage S3-compatible`) + **Web SPA** (`React 19 + TypeScript + TailwindCSS + Apache ECharts + Three.js`)
- **Phạm vi bao phủ:** Toàn bộ **18 phân hệ gốc (`MOD-001` – `MOD-018`)** + **Cổng xác thực (`Trang 00`)** + **Quản lý Tài liệu & SOP (`/documents`)**.
- **Tiêu chuẩn tuân thủ:** **ISO 15189:2022**, **QĐ 2429/QĐ-BYT**, **CLSI (22 chuẩn xác nhận)**, **ISO 13528**, **21 CFR Part 11** *(Audit Trail bất biến & Toàn vẹn dữ liệu)*.
- **Ngày cập nhật:** `2026-12-02`
- **Trạng thái tổng thể:** **`MASTER BASELINE — READY FOR IMPLEMENTATION`**

---

## MỤC LỤC TỔNG THỂ

1. **PHẦN I — KIẾN TRÚC TỔNG THỂ, CÔNG NGHỆ RUST NATIVE & MÔ HÌNH MULTI-TENANT**
   - 1.1. Tổng quan & 12 Nguyên tắc Hoạt động Bất biến
   - 1.2. Sơ đồ Kiến trúc Hệ thống & Cấu trúc Cargo Workspace (`vietqora`)
   - 1.3. Ngăn xếp Công nghệ Chuẩn hóa (`v3.0-RS`)
   - 1.4. Mô hình Tài khoản 3 Tầng (`ACC-001`–`003`), Vòng đời Lab (`LAB-01`–`05`) & Ma trận Phân quyền 2 Lớp
   - 1.5. Bản đồ Toàn bộ 19 Phân hệ & 18 Quy tắc Nghiệp vụ (`WS-BR-001`–`018`)
   - 1.6. 05 Chu trình Vận hành Khép kín Liên phân hệ
2. **PHẦN II — DESIGN SYSTEM NỀN & CỔNG XÁC THỰC (`Trang 00`)**
   - 2.1. Design System Nền (`Clinical Compact` · `Taste Skill` · `Modern Web Guidance` · `Astrys4`)
   - 2.2. Cổng Đăng nhập (`/login`), Auto-Lock 30 phút, Đăng ký Lab (`/register-lab`, `/lab-status`) & `Super Lab Switcher` (`/super/labs`)
3. **PHẦN III — ĐẶC TẢ CHI TIẾT & MÔ PHỎNG MÀN HÌNH TOÀN BỘ PHÂN HỆ**
   - 3.1. `MOD-001` (`/dashboard`) — Tổng quan & Khung Điều hướng Toàn hệ thống `[LOCKED]`
   - 3.2. `MOD-014` (`/equipment-inventory`) — Thiết bị LIS & Quản lý Kho Vật tư Hóa chất FEFO 2429-BYT
   - 3.3. `MOD-003-CAT` (`/catalogs`) — Danh mục Xét nghiệm, Lô chuẩn (`LOT`) & Chỉ số `[LOCKED]`
   - 3.4. `MOD-003` (`/iqc`) — Nội kiểm IQC Nâng cao (Westgard, Six Sigma, Hard-Lock) `[LOCKED]`
   - 3.5. `MOD-013` (`/lis-bridge`) — Cầu nối Thiết bị LIS & Đồng bộ Ngoại tuyến `[LOCKED]`
   - 3.6. `MOD-011` (`/eqa`) — Ngoại kiểm EQA (`ISO 13528` & `XN.QTQL.016-BM.01`) `[LOCKED]`
   - 3.7. `MOD-012` (`/capa`) — Quản lý Sự cố & SKPH / CAPA (`XN.QTQL.025-BM.01`) `[LOCKED]`
   - 3.8. `MOD-002` (`/validation`) — Xác nhận Giá trị Sử dụng Phương pháp, Sinh phẩm & Hóa chất (22 chuẩn Plugin) `[LOCKED]`
   - 3.9. `MOD-004` (`/iso-2429`) — Tủ Hồ sơ 2429-BYT theo Năm — 12 Ngăn Chuyên biệt `[LOCKED]`
   - 3.10. `/documents` — Quản lý Tài liệu, SOP & Biểu mẫu `[LOCKED]`
   - 3.11. `MOD-015` (`/calendar`) — Lịch Công việc & Trung tâm Cảnh báo 6 Nguồn Thời gian thực `[LOCKED]`
   - 3.12. `MOD-016` (`/reports`) — Báo cáo BI & Phân tích Tổng hợp Toàn hệ thống (18 Phân hệ) `[LOCKED]`
   - 3.13. `MOD-005` – `MOD-010` — Nhóm Thư viện & Tri thức (2 Khu vực: Xem & Content Studio) `[LOCKED]`
   - 3.14. `MOD-017` (`/system-admin`) & `MOD-018` (`/audit-logs`) — Quản trị Hệ thống, Đa Lab & Nhật ký Kiểm toán Bất biến `[LOCKED]`
4. **PHẦN IV — MÔ HÌNH DỮ LIỆU RUST, SƠ ĐỒ CSDL POSTGRESQL RLS & HỢP ĐỒNG API**
   - 4.1. Thực thể Dữ liệu Rust Chuẩn hóa (`crates/vietqora-domain`)
   - 4.2. Lược đồ Cơ sở dữ liệu PostgreSQL (43 Bảng & Core SQL Schema + RLS + Append-Only Audit)
   - 4.3. Hợp đồng API RESTful & Realtime (`Axum /api/v1`)
5. **PHẦN V — LỘ TRÌNH TRIỂN KHAI & TIÊU CHUẨN NGHIỆM THU (5 GIAI ĐOẠN)**

---

# PHẦN I — KIẾN TRÚC TỔNG THỂ, CÔNG NGHỆ RUST NATIVE & MÔ HÌNH MULTI-TENANT

## 1.1. Tổng quan & 12 Nguyên tắc Hoạt động Bất biến

Hệ thống **VietQora** được xây dựng theo mô hình **Web-First SPA SaaS đa phòng xét nghiệm (Multi-Tenant)** trên nền tảng **Modular Monolith Rust Native**, kết hợp **Cầu nối Thiết bị Cục bộ (`vietqora-edge-bridge` — tệp thực thi tĩnh)** và chế độ **Đồng bộ Ngoại tuyến (`SQLite WAL`)**.

Mỗi Phòng xét nghiệm (**Lab / Tenant**) là một đơn vị vận hành độc lập, sở hữu tài khoản quản trị riêng (`ACC-002`, quan hệ `1-to-1`), danh sách thành viên riêng (`ACC-003`), ma trận phân quyền 2 lớp riêng, dữ liệu cách ly tuyệt đối ở tầng biên dịch (Rust `TenantTx` Guard) và **PostgreSQL Row-Level Security (RLS)**.

### 12 Nguyên tắc Hoạt động Cốt lõi:
1. Một hệ thống quản lý nhiều Lab độc lập (`Multi-Tenant SaaS`).
2. Mỗi tài khoản Lab (`ACC-002`) chỉ quản trị **chính xác một Lab** (`WS-BR-003`).
3. Các Lab hoạt động độc lập, tuyệt đối không ảnh hưởng dữ liệu và cấu hình của nhau (`WS-BR-009`, `WS-BR-010`).
4. Các Lab dùng chung khung cấu trúc chức năng nhưng sở hữu dữ liệu và cấu hình riêng (`WS-BR-013`).
5. Thành viên Lab (`ACC-003`) chỉ hoạt động trong Lab được phân công, không thể tự chuyển Lab (`WS-BR-007`).
6. Tài khoản Super (`ACC-001`) quản trị toàn hệ thống và chuyển ngữ cảnh Lab qua `Lab Switcher` (`WS-BR-002`, `WS-BR-011`).
7. Lab đăng ký mới bắt buộc ở trạng thái `LAB-01 (Pending)` và phải được Super phê duyệt trước khi hoạt động (`WS-BR-004`).
8. Kiến trúc sẵn sàng thương mại hóa đa khách hàng (gói thuê bao, hạn mức thành viên/thiết bị/lưu trữ — `WS-BR-014`).
9. **Cấm tuyệt đối lưu PII bệnh nhân (`BR-002`, `NFR-015`):** Cưỡng chế bằng Rust `Newtype` ẩn danh + `Tower` Middleware + `vietqora-edge-bridge`; cắt bỏ mọi định danh bệnh nhân (họ tên, CCCD, ngày sinh, phân đoạn `P`/`PID` của ASTM/HL7), chỉ lưu mã QC ẩn danh.
10. **Độc lập cấu trúc 3 phân hệ kỹ thuật cốt lõi (`WS-BR-015`–`018`):** `Xác nhận PP` (`MOD-002`), `Nội – Ngoại Kiểm` (`MOD-003`/`011`) và `2429-BYT` (`MOD-004`) liên kết nghiệp vụ chặt chẽ qua ID tham chiếu nhưng **tách biệt hoàn toàn về cấu trúc schema/module**.
11. **Động cơ toán học cô lập thuần Rust (`vietqora-calc-engine`):** Toàn bộ các phép tính thực thi ở `IEEE 754 f64`, `#![forbid(unsafe_code)]`, `0` phụ thuộc HTTP/DB, kiểm chứng 100% theo chuẩn CLSI/ISO/Westgard và biên dịch dùng chung cho Server, Edge và **WASM**.
12. **Toàn vẹn kiểm toán chuẩn ISO 15189 & 21 CFR Part 11 (`NFR-013`, `NFR-020`):** Nhật ký hệ thống (`audit_logs`, `sys_auth_sessions_log`), thẻ kho (`inv_stock_transactions`) và hồ sơ CAPA/Xác nhận/Báo cáo/Tủ 2429 đã khóa (`LOCKED`) bất biến (`INSERT`-only + `SHA-256 Hash Chain`), cưỡng chế bằng mẫu **Type-State** trong Rust.

---

## 1.2. Sơ đồ Kiến trúc Hệ thống & Cấu trúc Cargo Workspace (`vietqora`)

```text
+---------------------------------------------------------------------------------------------+
|  MANG NOI BO PHONG XET NGHIEM (LAN)              |  MAY CHU UNG DUNG (CLOUD / ON-PREMISE)   |
|                                                  |                                          |
|  [May XN: AU480, Cobas, Sysmex, ACL...]          |  +------------------------------------+  |
|       | (RS-232 COM / TCP-IP / File)             |  |  FRONTEND SPA (React 19/TS +       |  |
|       v                                          |  |  Tailwind + ECharts + Three.js 3D) |  |
|  +------------------------------------+          |  +-----------------+------------------+  |
|  | vietqora-edge-bridge (Rust Binary) |  HTTPS   |                    | REST / SSE / WS     |
|  |  • Parser ASTM / HL7 / CSV         | =======> |  +-----------------v------------------+  |
|  |  • Loc sach 100% PII (Zero-PII)    |  (mTLS)  |  | vietqora-api (Rust / Axum + Tokio) |  |
|  |  • Hộp đen SQLite WAL (Offline)    |          |  |  • Supabase Auth Hybrid (JWKS, 2FA, Lock) |
|  +------------------------------------+          |  |  • RBAC + Permission Flags + RLS        |
|                                                  |  |  • vietqora-calc-engine (f64)           |
|                                                  |  |  • vietqora-reports (typst + xlsx)      |
|                                                  |  |  • vietqora-worker (Alerts/Backup)      |
|                                                  |  +--------+----------------------+-------+
|                                                  |           |                      |       |
|                                                  |  +--------v-----------+   +------v-------+
|                                                  |  | Supabase PG 16/17  |   | Supabase S3  |
|                                                  |  | (RLS + Auth + JSONB)|  | Storage/MinIO|
|                                                  |  +--------------------+   +--------------+
+---------------------------------------------------------------------------------------------+
```

### Cấu trúc Cargo Workspace (`Cargo.toml`)

```text
vietqora/
├── Cargo.toml                        # Workspace root & shared dependency pinning
├── crates/
│   ├── vietqora-domain/              # Entities, Value Objects, Type-State (LAB-01..05, Lock), RBAC/Flags, Zero-PII
│   ├── vietqora-db/                  # SQLx (PostgreSQL 16/17), RLS TenantTx guard, repositories, Audit Hash Chain
│   ├── vietqora-calc-engine/         # Thuần Rust (f64, #![forbid(unsafe_code)], wasm32): Westgard, Six Sigma,
│   │                                 # ISO 13528 EQA, 2429-BYT Scorer, và ProtocolRegistry (22 chuẩn CLSI/ISO)
│   ├── vietqora-reports/             # Xuất PDF (typst native), Excel (rust_xlsxwriter), ZIP, SHA-256
│   ├── vietqora-storage/             # Supabase Storage S3-compatible / MinIO client (Presigned URL, SHA-256, tenant prefix)
│   ├── vietqora-worker/              # Tokio cron: Alert 6 nguồn, Escalation 3 tầng, Backup AES-256, Mail/Zalo/Tele
│   ├── vietqora-api/                 # Axum HTTP/REST + SSE/WebSocket server, Supabase Auth Hybrid/RBAC/PII Tower layers, utoipa OpenAPI 3.1
│   ├── vietqora-edge-bridge/         # Static Binary tại PXN: TCP/IP, tokio-serial COM, File watcher, ASTM/HL7/ASCII, SQLite WAL
│   └── vietqora-lis-sim/             # Trình giả lập máy xét nghiệm (TCP, COM ảo, File Drop) phục vụ kiểm thử tự động
├── supabase/                         # Hạ tầng Supabase cục bộ: migrations/ (43 bảng + RLS), tests/ (pgTAP), seed.sql
├── web/                              # Frontend SPA (Vite + React 19 + TypeScript + TailwindCSS + ECharts + Three.js)
└── docs/                             # IMPLEMENTATION_PLAN.md (v3.0-RS), reference/ và hồ sơ đặc tả [LOCKED]
```

---

## 1.3. Ngăn xếp Công nghệ Chuẩn hóa (`v3.0-RS`)

| Lớp kiến trúc | Công nghệ lựa chọn | Chi tiết kỹ thuật & Lý do lựa chọn |
| :--- | :--- | :--- |
| **Frontend SPA** | **React 19 + TypeScript + TailwindCSS + Apache ECharts + Three.js** | Giao diện `Clinical Compact` mượt mà, biểu đồ L-J/Six Sigma/Pareto/Radar sắc nét, xem mô hình 3D WebGL (`.glb`/`.gltf`), cập nhật thời gian thực qua SSE và nhúng `vietqora-calc-engine` (WASM). |
| **Backend & API** | **Rust + Axum + Tokio + Tower** (`serde`, `validator`, `utoipa`) | Hiệu năng cực cao, an toàn bộ nhớ, tiêu thụ RAM rất thấp (`<150MB`), tự sinh OpenAPI 3.1 (`utoipa`), chuẩn lỗi `RFC 9457`, kiểm soát RBAC/Zero-PII ở tầng middleware. |
| **Động cơ Toán học** | **`vietqora-calc-engine`** (`statrs` + `nalgebra`, `#![forbid(unsafe_code)]`) | Chính xác `IEEE 754 f64`, `0` phụ thuộc I/O; bao phủ Westgard, Six Sigma, CUSUM, Youden, OPSpecs, **22 chuẩn XNGTSD CLSI/ISO/2429-BYT** (`ANOVA`, `WLS`, `Passing-Bablok`, `Deming`, `Grubbs`, `ESD`, `Fisher`, `Probit`) và EQA `ISO 13528`. |
| **CSDL Chính** | **Supabase PostgreSQL (16/17) + SQLx (Compile-time Checked SQL)** | Quản lý migration qua `supabase/migrations/` + `pgTAP`; SQLx kiểm tra SQL & kiểu dữ liệu ngay khi biên dịch; cưỡng chế **Row-Level Security (RLS)** qua `TenantTx`, `JSONB` cho Plugin XNGTSD, `pg_trgm` + `unaccent` tìm kiếm tiếng Việt không dấu `<100ms`. |
| **Báo cáo PDF/Excel** | **`typst` (PDF) + `rust_xlsxwriter` (Excel)** | Biên dịch PDF vector cực nhanh không cần Chrome/Headless browser; xuất chuẩn Excel 16 sheet 2429-BYT, Thẻ kho BYT, Sổ IQC, Báo cáo BI kèm `SHA-256`. |
| **Lưu trữ Tệp** | **Supabase Storage (S3-compatible) / MinIO** | Lưu mọi bằng chứng (`PDF/Word/Excel/Ảnh/3D .glb`) qua giao thức S3 (`S3_ENDPOINT`) cách ly tuyệt đối theo prefix `tenant_id` (`{tenant_id}/{module}/{owner_id}/...`), quy trình 2 bước `presign` → `commit` xác thực **`SHA-256`**. |
| **Xác thực & Bảo mật** | **Supabase Auth Hybrid + `vietqora-api` (`JWKS`, `TOTP 2FA`, `Ed25519`, `rustls`)** | Hạ tầng Supabase Auth (`auth.users`, JWKS JWT) kết hợp lớp nghiệp vụ tại `vietqora-api`: đăng nhập kép Email/Mã NV (`POST /api/v1/auth/login`), khóa sai 5 lần/1p & 11 lần/30p, Auto-Lock 30 phút, TOTP 2FA, ký `Edge Device Token` bằng `Ed25519` và chuỗi băm kiểm toán `SHA-256 Hash Chain`. |
| **Cầu nối LIS Cục bộ** | **`vietqora-edge-bridge`** (`tokio-serial`, `tokio::net`, `notify`, `nom`/`winnow`, `rusqlite`) | Đóng gói 1 tệp binary tĩnh duy nhất (~10–15MB) cho Windows/Linux; hỗ trợ `TCP/IP`, `COM/RS232`, `FILE`, `NONE`; lọc sạch 100% PII và lưu đệm `SQLite WAL`. |
| **Kiểm thử & CI/CD** | **`cargo nextest` + `proptest` + `Playwright` + `vietqora-lis-sim`** | Kiểm thử song song, fuzzing toán học & parser LIS, kiểm toán bảo mật `cargo audit`, `cargo deny`, `cargo clippy -D warnings` trên `Docker distroless`. |

---

## 1.4. Mô hình Tài khoản 3 Tầng (`ACC-001`–`003`), Vòng đời Lab & Ma trận Phân quyền 2 Lớp

### 1.4.1. Mô hình Tài khoản 3 Tầng & 6 Vai trò RBAC
| Mã | Loại tài khoản | Vai trò RBAC | Phạm vi quản lý | Cơ chế tùy biến quyền |
| :--- | :--- | :--- | :--- | :--- |
| **`ACC-001`** | **Super** | `SUPER_ADMIN` | **Toàn bộ hệ thống / Tất cả Lab** | Quản lý thương mại/gói cước/giới hạn Lab (`/super/labs`), đối sánh đa Lab (`MOD-016`), chuyển Lab qua `Lab Switcher`; mọi thao tác can thiệp ghi dấu `actor_is_super = true`; không sửa/xóa Audit Logs. |
| **`ACC-002`** | **Quản trị Lab** | `LAB_ADMIN` | **Chính xác `1` Lab (`1-to-1`)** | Toàn quyền quản trị thông tin, cấu hình, nhân sự, phân quyền 2 lớp, sao lưu và toàn bộ nghiệp vụ trong Lab của mình. |
| **`ACC-003`** | **Thành viên Lab** | `TRUONG_KHOA`, `QA`/`QLKT`, `LAB_STAFF`, `VIEWER` | **Chính xác `1` Lab được phân công** | Phân quyền chi tiết theo vai trò nền + **7 Cờ quyền nhạy cảm (`Permission Flags`)** + **Phân quyền theo phạm vi (`Scoped Permissions`)** cho 12 ngăn 2429, `/documents`, và 6 phân hệ Tri thức (`MOD-005`–`010`). |

### 1.4.2. Lớp 2 — 7 Cờ Quyền Nhạy cảm (`Permission Flags`)
1. `VIEW_INVENTORY_FINANCIAL`: Xem cột giá trị tiền tồn kho, chi phí hủy hết hạn & chi phí bảo trì trên Trang `01` và `MOD-016`.
2. `EMERGENCY_UNLOCK_HARDLOCK`: Mở khóa khẩn cấp máy đang `Hard-Lock` trên Trang `03` (bắt buộc nhập lý do & ghi vết đỏ).
3. `REOPEN_LOCKED_PERIOD`: Mở khóa ngược sổ IQC tháng / đợt EQA / phiếu SKPH đã đóng (chỉ cấp cho `TRUONG_KHOA` / `LAB_ADMIN`).
4. `APPROVE_VALIDATION_DOSSIER`: Ký duyệt `Chốt hồ sơ` XNGTSD (`MOD-002`) và tự động mở khóa Lô Kho FEFO.
5. `MANAGE_LIS_BRIDGE_SANDBOX`: Cấu hình cổng `COM/TCP/FILE`, Driver Profile và chạy Sandbox tại Trang `04`.
6. `EXPORT_RAW_BI_DATA`: Xuất dữ liệu thô (`CSV/JSON`) hàng loạt từ `MOD-016`.
7. `VIEW_EXPORT_AUDIT_LOGS`: Tra cứu và xuất Biên bản Kiểm toán từ `MOD-018`.

> **Khóa Chỉ đọc 2 Lớp cho `VIEWER` & Cấp 2:** Frontend ẩn toàn bộ nút Ghi/Sửa/Xóa/Tải lên/Duyệt; Backend Axum Middleware + PostgreSQL RLS chặn tuyệt đối `403 Forbidden` mọi yêu cầu `POST/PUT/PATCH/DELETE` và chặn cấp `Presigned Upload URL` lên S3.

---

## 1.5. Bản đồ Toàn bộ 19 Phân hệ & 18 Quy tắc Nghiệp vụ (`WS-BR-001`–`018`)

| Nhóm Drawer | Mã MOD | Route URL | Tên Phân hệ | Quyền Đặc thù / Trạng thái |
| :--- | :--- | :--- | :--- | :--- |
| **0. Xác thực** | `Trang 00` | `/login`, `/register-lab`, `/lab-status`, `/super/labs` | Cổng Đăng nhập, Trạng thái Lab & Super Admin | Ed25519 JWT, 2FA, Auto-Lock 30p `[LOCKED]` |
| **1. Tổng quan** | `MOD-001` | `/` · `/dashboard` | Tổng quan (Dashboard) & App Shell | Role-Adaptive + Realtime SSE `[LOCKED]` |
| **2. Nội – Ngoại kiểm** | `MOD-003-CAT` | `/catalogs` | Danh mục Xét nghiệm, Lô QC & Giới hạn TEa | Master–Detail, Clone, Mapping LIS `[LOCKED]` |
| | `MOD-003` | `/iqc` | Nội kiểm IQC Nâng cao (Westgard, Six Sigma, Hard-Lock) | 4 Tab, 1–3 mức, Flag Hard-Lock `[LOCKED]` |
| | `MOD-011` | `/eqa` | Ngoại kiểm EQA (`ISO 13528`, `XN.QTQL.016-BM.01`) | 2 Giai đoạn, 4 Vị trí tệp, 4 Biểu đồ `[LOCKED]` |
| **3. QL Chất lượng** | `MOD-002` | `/validation` | Xác nhận Phương pháp, Sinh phẩm & Hóa chất (22 chuẩn) | Kiến trúc Plugin `ProtocolRegistry` `[LOCKED]` |
| | `MOD-012` | `/capa` | Sự cố & SKPH / CAPA (`XN.QTQL.025-BM.01`) | Bằng chứng 5 vị trí (tùy chọn tệp) `[LOCKED]` |
| | `MOD-004` | `/iso-2429` | Tủ Hồ sơ 2429-BYT theo Năm (12 Ngăn Chuyên biệt) | **2 Cấp bậc:** Quản trị/Chỉ định vs Chỉ xem `[LOCKED]` |
| | `DOC` | `/documents` | Quản lý Tài liệu, SOP & Biểu mẫu | **2 Cấp bậc:** Quản lý/Ban hành vs Chỉ xem `[LOCKED]` |
| **4. Vận hành Lab** | `MOD-014` | `/equipment-inventory` | Thiết bị LIS & Kho FEFO 2429-BYT | Flag `VIEW_INVENTORY_FINANCIAL` (Ẩn tiền) |
| | `MOD-013` | `/lis-bridge` | Cầu nối LIS & Đồng bộ Ngoại tuyến | Edge Binary, Zero-PII, SQLite WAL `[LOCKED]` |
| | `MOD-015` | `/calendar` | Lịch Công việc, Cảnh báo 6 Nguồn & Bàn giao Ca | Leo thang 3 tầng, Ủy quyền, `.ics` `[LOCKED]` |
| **5. BC & Quản trị** | `MOD-016` | `/reports` | Báo cáo BI & Phân tích Tổng hợp (Phủ 18 MOD) | Gói Xem xét Lãnh đạo, Multi-Lab `[LOCKED]` |
| | `MOD-017` | `/system-admin` | Quản trị Hệ thống, Đa Lab & Phân quyền 2 Lớp | `LAB_ADMIN` & `SUPER_ADMIN` `[LOCKED]` |
| | `MOD-018` | `/audit-logs` | Nhật ký Kiểm toán Bất biến (`Hash Chain`) | `Append-Only` (Cấm UPDATE/DELETE) `[LOCKED]` |
| **6. Thư viện & Tri thức** | `MOD-005`–`010` | `/slides`, `/test-library`, `/3d-simulation`, `/regulations`, `/news`, `/articles` | Tiêu bản, Thư viện XN, Mô phỏng 3D, Văn bản, Tin tức, Bài viết | **2 Khu vực:** Xem toàn Lab vs Content Studio (`LAB_ADMIN` / Chỉ định) `[LOCKED]` |

### 18 Quy tắc Nghiệp vụ Bất biến (`WS-BR-001`–`018`):
- `WS-BR-001`–`003`: 03 loại tài khoản (`Super`, `Lab`, `Thành viên Lab`); Super quyền cao nhất; `1` tài khoản Lab chỉ quản trị chính xác `1` Lab (`1-to-1`).
- `WS-BR-004`–`008`: Lab đăng ký mới ở `LAB-01 (Pending)` chờ Super duyệt; tài khoản Lab vừa là Admin vừa là thành viên Lab; Thành viên do Lab tạo, không tự chuyển Lab, phân quyền chi tiết do Lab thiết lập.
- `WS-BR-009`–`014`: Các Lab cách ly tuyệt đối (`PostgreSQL RLS` + `TenantTx`); Super chuyển Lab qua `Lab Switcher`; Lab & Thành viên tự động vào đúng Lab; dùng chung khung chức năng, cấu hình & dữ liệu riêng; sẵn sàng thương mại hóa đa khách hàng.
- `WS-BR-015`–`018`: Xác nhận (`MOD-002`), Nội – Ngoại Kiểm (`MOD-003`/`011`) và `2429-BYT` (`MOD-004`) liên kết chặt chẽ qua ID tham chiếu nhưng giữ độc lập hoàn toàn về cấu trúc chức năng.

---

## 1.6. 05 Chu trình Vận hành Khép kín Liên phân hệ

1. **Chu trình 1 — Khởi tạo Nền tảng (Onboarding):** Đăng ký Lab (`LAB-01`) $\rightarrow$ Super duyệt (`LAB-04 Active`) $\rightarrow$ Khai báo Nhân sự & Phân quyền (`/system-admin`) $\rightarrow$ Thiết lập Thiết bị & LIS (`/equipment-inventory` Tab 1) $\rightarrow$ Nhập kho FEFO (`Tab 2`) $\rightarrow$ Khởi tạo Lô QC & Mapping LIS (`/catalogs`) $\rightarrow$ Kích hoạt Westgard & Hard-Lock (`/iqc`).
2. **Chu trình 2 — Kiểm chuẩn Hàng ngày (Daily IQC & Hard-Lock):** Kiểm tra Bàn giao Ca & Dashboard SSE (`/dashboard`, `/calendar`) $\rightarrow$ Nhận KQ tự động từ `vietqora-edge-bridge` hoặc nhập tay/Excel (`/iqc`) $\rightarrow$ `vietqora-calc-engine` đánh giá 12 quy tắc Westgard + `7T` + Across-Level trong $<2\text{s}$ $\rightarrow$ Vẽ L-J & tự mở khóa Hard-Lock nếu đạt.
3. **Chu trình 3 — Cảnh báo Lỗi & Khắc phục (Alert to CAPA):** Vi phạm nghiêm trọng / Máy hỏng / Lô hết HSD $\rightarrow$ Bật cảnh báo SSE & leo thang 3 tầng (`/calendar` & Header) $\rightarrow$ Mở phiếu `SKPH-YYYY-NNN` (`/capa`) $\rightarrow$ Phân tích `5-Why`/`5M` $\rightarrow$ Hành động Khắc phục/Phòng ngừa & Bằng chứng đúng vị trí $\rightarrow$ Đánh giá hiệu quả & khóa cứng `SHA-256`.
4. **Chu trình 4 — Thẩm định Lô mới & Phương pháp (`MOD-002`):** Lô Kho ở trạng thái `CHỜ NGHIỆM THU` (`/equipment-inventory`) $\rightarrow$ Mở Hồ sơ XNGTSD (`/validation`, 22 chuẩn Plugin) $\rightarrow$ Chốt hồ sơ `ĐẠT` tự động mở khóa Lô Kho sang `ĐÃ NGHIỆM THU`; `KHÔNG ĐẠT` tự cách ly Kho & mở SKPH.
5. **Chu trình 5 — Ngoại kiểm, Báo cáo BI & Tủ Hồ sơ 2429-BYT:** Chạy EQA 2 giai đoạn (`/eqa`) $\rightarrow$ Tổng hợp BI & Gói Xem xét Lãnh đạo (`/reports`) $\rightarrow$ Gắn bằng chứng sống tự động theo năm tài chính vào **Tủ Hồ sơ 2429-BYT 12 Ngăn** (`/iso-2429`), đồng bộ SOP (`/documents`) và lưu vết bất biến (`/audit-logs`).

---

# PHẦN II — DESIGN SYSTEM NỀN & CỔNG XÁC THỰC (`Trang 00`)

## 2.1. Design System Nền (`[LOCKED]`)

1. **Clinical Compact:** Nền xám y tế dịu (`#F8FAFC`), bề mặt thẻ trắng (`#FFFFFF`), viền phân tách mảnh (`#E2E8F0`), màu thương hiệu Xanh y tế đậm (`#0F4C81`). Mật độ bảng tối ưu (`36–40px`/dòng), mọi cột số liệu định lượng bật `font-variant-numeric: tabular-nums` và căn phải.
2. **Taste Skill & Modern Web Guidance:** Loại bỏ gradient lòe loẹt/đổ bóng nặng; phân cấp bằng tương phản kiểu chữ & viền `1px` sắc cạnh; đạt **Core Web Vitals** (`INP < 200ms`, `CLS = 0`), hỗ trợ điều hướng bàn phím (`Tab`, `Enter`, `Esc`, `Ctrl+K`, `F9`).
3. **Bảng màu Trạng thái Ngữ nghĩa:** Xanh lá (`#16A34A` — `OK` / Đạt / Active), Vàng–Cam (`#D97706` — `WARNING` $1_{2s}$ / Cận HSD / Sắp đến hạn), Đỏ (`#DC2626` — `REJECT` $1_{3s}, R_{4s}$ / Hết HSD / `Hard-Lock` / Quá hạn / Máy hỏng), Tím đậm (`#6D28D9` — `Super Mode` / Hồ sơ khóa cứng `LOCKED SHA-256`).
4. **Tương tác Form (`Right Drawer`):** Toàn bộ thao tác `+ Thêm mới`, `Sửa`, `Chi tiết`, `Duyệt` mở **Drawer trượt từ cạnh phải** (`480px` cho form gọn, `720px` cho form phức tạp). Chỉ dùng `Confirm Dialog` nhỏ cho hành động không thể hoàn tác. Responsive 3 Breakpoint: Desktop ($\ge 1024\text{px}$), Tablet ($768\text{--}1023\text{px}$), Mobile ($\le 767\text{px}$).

## 2.2. Cổng Đăng nhập (`/login`), Auto-Lock 30 phút, Đăng ký Lab & `Super Lab Switcher` (`/super/labs`) — `[LOCKED]`

- **Định danh kép & Chống dò mật khẩu 2 tầng (`/login`):** Chấp nhận cả Email lẫn Mã NV/Username; sai lần `1–4` báo lỗi chung; **sai 5 lần liên tiếp khóa tạm 1 phút** (`00:59`); **sai từ lần thứ 11 khóa 30 phút** (`29:59`), ghi nhận vào `sys_auth_sessions_log`. Kho Tri thức khóa kín 100% trước đăng nhập.
- **Auto-Lock 30 phút:** Tự động khóa màn hình sau **30 phút** (`1.800s`) không thao tác (cảnh báo đếm ngược ở 10 giây cuối); lớp phủ làm mờ giữ nguyên dữ liệu đang nhập dở trên form/Drawer; hỗ trợ nút `[Đổi tài khoản / KTV ca sau]`.
- **Vòng đời Đăng ký Lab (`/register-lab` & `/lab-status`):** Đăng ký tối giản (`LAB-01 Pending`) $\rightarrow$ Super duyệt (`LAB-02 Approved`, chọn bật/tắt **Miễn phí** hoặc **Dùng thử 6 tháng** mặc định) $\rightarrow$ Email kích hoạt (`LAB-04 Active`). Hết hạn/tạm ngưng chuyển `LAB-05 Suspended` và chặn `403` tại `/lab-status`.
- **Cổng Quản trị Thương mại `/super/labs`:** Giới hạn trần tổng số Lab (`Max Labs`), quản lý gói (`Miễn phí`, `Dùng thử 6T`, `1/2/3 năm`, `Vĩnh viễn`), cảnh báo sắp hết hạn $\le 30$ ngày chỉ hiện với `ACC-002`; khi Super vào Lab có thanh **`Super Context Banner`** tím đậm (`32px`) ghim trên cùng.

---

# PHẦN III — ĐẶC TẢ CHI TIẾT & MÔ PHỎNG MÀN HÌNH TOÀN BỘ PHÂN HỆ

## 3.1. `MOD-001` (`/dashboard`) — Tổng quan & Khung Điều hướng Toàn hệ thống `[LOCKED]`

- **Khung Điều hướng (`App Shell`):** Drawer bên trái có menu con xổ dọc (`Accordion`) tổ chức cố định **6 nhóm**; Top Header cố định gồm Bộ chuyển Lab (`SUPER_ADMIN`), Tìm kiếm toàn cục (`Ctrl+K`), chỉ báo sóng `LIS Edge Bridge`, Chuông Cảnh báo 6 Nguồn, nút `[Bàn giao Ca trực]` và `[Khóa màn hình ngay]`.
- **Thích ứng theo Vai trò (`Role-Adaptive`):** `TRUONG_KHOA`/`LAB_ADMIN` xem toàn bộ 6 KPI & hồ sơ chờ ký; `QA` ưu tiên vi phạm Westgard, hạn EQA, SKPH, tiến độ 2429; `LAB_STAFF` lọc gọn theo bộ phận/máy trực; `VIEWER` chỉ đọc.
- **Hiệu năng:** `GET /api/v1/dashboard/summary` chạy song song (`tokio::try_join!`) tải $< 150\text{ms}$ + đẩy delta thời gian thực qua SSE (`HARD_LOCK_CHANGED`, `LIS_STATUS_CHANGED`, `ALERT_CREATED`).

```text
+---------------------------------------------------------------------------------------------------+
| [=] VIETQORA v3.0-RS | Lab: [Khoa XN - BV Da khoa Trung tam v]  [Tim nhanh (Ctrl+K)...]           |
|                      | [LIS: Online (4/4)] [Chuong: 3 Do / 5 Vang] [Ban giao Ca] [TK Hung v][Lock]|
+----------------------+----------------------------------------------------------------------------+
| DRAWER NAVIGATION    | TONG QUAN VAN HANH PHONG XET NGHIEM — Thu 4, 02/12/2026 (Ca Sang)          |
| (6 Nhom xo doc)      | [Bo loc: Toan khoa / Bo phan v]   [+ Nhap IQC] [+ Tao SKPH] [Xuat Tom tat] |
|----------------------|----------------------------------------------------------------------------|
| 1. Tong quan         | === TANG 1: 6 THE KPI SONG THOI GIAN THUC (Bam 1 cham mo phan he goc) ===  |
| 2. Noi-Ngoai kiem    | [1. IQC: 97.6% · 1 HARD-LOCK!] [2. EQA: 1 sap han] [3. TB/Kho: 0 hong,3can]|
| 3. QL Chat luong     | [4. LIS: Online 4/4]           [5. SKPH: 5 mo, 1 tre] [6. Canh bao: 3D/5V] |
| 4. Van hanh Lab      |----------------------------------------------------------------------------|
| 5. BC & Quan tri     | === TANG 2: TRUNG TAM DIEU HANH (60% - 40%) ===                            |
| 6. Thu vien Tri thuc | [TRAI: Trang thai May XN & IQC hom nay] | [PHAI: Canh bao & Viec cua toi]  |
|                      |----------------------------------------------------------------------------|
|                      | === TANG 3: XU HUONG & TRI THUC MOI (60% - 40%) ===                        |
|                      | [TRAI: ECharts IQC 30d / Sigma / 2429]  | [PHAI: Van ban/SOP can doc & Tin]|
+----------------------+----------------------------------------------------------------------------+
```

---

## 3.2. `MOD-014` (`/equipment-inventory`) — Thiết bị LIS & Quản lý Kho Vật tư Hóa chất FEFO 2429-BYT

- **Phân quyền Giá trị tiền:** Cột **Đơn giá / Thành tiền** ẩn hoàn toàn với `LAB_STAFF` & `VIEWER`; chỉ hiện khi có cờ `VIEW_INVENTORY_FINANCIAL`.
- **Tab 1 — Thiết bị, Dụng cụ & LIS (Bảng 8 cột):** Phân 4 nhóm *(1. Máy XN chính · 2. Thiết bị hỗ trợ & Tủ ATSH/Lạnh · 3. Dụng cụ đo lường Pipet/Nhiệt kế: quy tắc `1 chiếc = 1 dòng` · 4. Hạ tầng CNTT)*. Cấu hình 4 kiểu kết nối (`TCP/IP`, `COM/RS232`, `FILE`, `NONE`), luồng đẩy QC tự động/Staging Queue, nút `[Ping LIS]`, `[+ Tạo CAPA]` khi `BROKEN`. Right Drawer `720px` gồm 3 tab: *Thông tin & LIS/QC*, *Nhật ký BT/HC/Sửa chữa* (3 mốc thời gian tính `Downtime` + kho chứng từ PDF/Ảnh), *Lý lịch & SOP máy*.
- **Tab 2 — Kho Vật tư & Hóa chất FEFO (5 Sub-tab):**
  1. *Giao dịch Nhập/Xuất hàng ngày (`INSERT`-only):* `IN`, `OUT`, `OPEN_VIAL` (tự cộng số ngày mở nắp), `DISCARD`, `ADJUST`; chặn xuất âm kho, chặn xuất lô hết HSD / `CHỜ NGHIỆM THU`; nút `[Đẩy sang Danh mục LOT]` cho lô IQC đạt nghiệm thu.
  2. *Tồn kho & Cảnh báo HSD (`KHO/HSD` — 11 cột):* Huy hiệu `OK` (Xanh), `CẬN HSD` (Vàng/Cam), `HẾT HSD` (Đỏ — tự khóa xuất kho & khóa chọn bên `/iqc`), `TỒN THẤP`.
  3. *Nghiệm thu Chất lượng Lô mới (Chương VII 2429-BYT):* Trạng thái `CHỜ NGHIỆM THU (Quarantine)` liên thông trực tiếp `MOD-002`.
  4. *Thẻ Kho BYT & Xuất 7 Biểu mẫu Kiểm kê (`.xlsx`/`.pdf` 4 cấp ký):* Biên bản kiểm kê, Sổ Nhập-Xuất-Tồn, Thẻ kho BYT, Phiếu Nhập/Xuất, BB Nghiệm thu lô, BC Cận/Hết hạn & Hủy, Bảng kê truy xuất LOT.
  5. *Danh mục Gốc (`Product Master`):* Ngưỡng tồn kho & ngưỡng HSD 2 chế độ (theo số ngày cố định hoặc `%` vòng đời lô).

---

## 3.3. `MOD-003-CAT` (`/catalogs`) — Danh mục Xét nghiệm, Lô chuẩn (`LOT`) & Chỉ số `[LOCKED]`

- **Bố cục Master – Detail 2 cột:**
  - *Cột trái (`32%` — `LOT Master`):* Thẻ Lô theo Khoa, Level (`L1/L2/L3`), nhãn `[Từ Kho]`, HSD đóng & mở nắp (chữ đỏ + khóa bên `/iqc` khi hết HSD), thao tác `Clone Lô` (mặc định xóa trắng Mean/SD, hỗ trợ dán KQ chạy thử tự lọc ngoại lai & tính lại Mean/SD/`%Bias EP26-A`) và `Mapping LIS` toàn diện (đa máy, hệ số quy đổi đơn vị, Hộp thư mã lạ `Unmapped Inbox`, kiểm thử `Dry-Run`).
  - *Cột phải (`68%` — `Analytes Detail` 11 cột):* Hỗ trợ đủ 3 kiểu dữ liệu: **Định lượng (`Quant`)**, **Bán định lượng (`Semi-Quant` — thang bậc `-, Tr, 1+..4+` hoặc hiệu giá `1:2..1:128`, biên độ $\pm 0/\pm 1$ bậc)** và **Định tính (`Qual` — khớp 100%)**. Hỗ trợ sửa nhanh trên bảng (`Inline Quick Edit` + Paste Excel) và **Lịch sử mốc hiệu lực `Mean/SD` bất biến (`CLSI C24`)** có tính gợi ý từ $\ge 20$ điểm IQC đạt gần nhất.

---

## 3.4. `MOD-003` (`/iqc`) — Nội kiểm IQC Nâng cao `[LOCKED]`

- **Tab 1 — Nhập liệu Đa nguồn & Linh hoạt 1–3 Mức:** Tiếp nhận từ 4 kênh (*Trực tiếp Máy XN `COM/TCP/FILE`*, *LIS trung tâm*, *Nhập tay dự phòng*, *Excel*); linh hoạt 1, 2 hoặc 3 mức QC; đánh giá tức thì 12 quy tắc Westgard + `7T` + Sigma Dynamic Rules; công tắc `[Kiểm tra chéo liên mức (R-4s / 2-2s): BẬT/TẮT]`.
- **Tab 2 — Biểu đồ Levey-Jennings / Step Chart, So sánh Đa máy & Xử lý Lỗi:** Vẽ L-J khớp từng mốc `CLSI C24` (`Apache ECharts` + `WASM`), Step Chart cho bán định lượng/định tính; công tắc `[So sánh đa máy (ISO 15189): TẮT/BẬT]`; Right Drawer `480px` xử lý lỗi với thẻ `Quick-Pick Troubleshooting`, tùy chọn loại trừ khỏi tính toán tháng nhưng **vẫn giữ điểm dạng tam giác rỗng có gạch chéo (`/!\`)** để kiểm toán và nút `[+ Chuyển CAPA]`.
- **Tab 3 — Phân tích Nâng cao & Ký duyệt Chốt sổ Tháng:** Bảng Six Sigma tháng ($\text{Sigma} = \frac{\text{TEa}\% - |\text{Bias}\%|}{\text{CV}\%}$), `Tabular CUSUM`, `Youden Plot`, `OPSpecs`, `EP26-A`; luồng ký duyệt 3 bước (`Đang mở` $\rightarrow$ `QA kiểm tra` $\rightarrow$ `Trưởng khoa ký duyệt & Khóa tháng`), xuất Sổ IQC Excel (nhúng đồ thị) & PDF `typst`.
- **Tab 4 — Lịch Chạy & Cơ chế Khóa cứng (`Hard-Lock`):** Kích hoạt khóa cứng khi vi phạm nghiêm trọng hoặc trễ lịch; tự mở khóa khi chạy lại đạt `PASS` hoặc mở khóa khẩn cấp có điều kiện (chỉ tài khoản có Flag `EMERGENCY_UNLOCK_HARDLOCK`, bắt buộc lý do & ghi vết đỏ).

---

## 3.5. `MOD-013` (`/lis-bridge`) — Cầu nối Thiết bị LIS & Đồng bộ Ngoại tuyến `[LOCKED]`

- **Tab 1 — Giám sát Cổng, Phản hồi 2 chiều & Nhật ký Khung tin:** Watchdog cảnh báo mất kết nối sau 5 phút lên Header; công tắc `[Gửi tín hiệu Hard-Lock về LIS: TẮT/BẬT]` từng máy; tự động tái xử lý (`Auto-Reprocess`) toàn bộ bản tin `Chờ Mapping` ngay khi QA ánh xạ xong ở `/catalogs`.
- **Tab 2 — Cấu hình Giao thức (`Driver Profiles`) & Sandbox (`ACC-002`):** Hồ sơ mẫu hãng máy (`ASTM E1381/E1394`, `HL7 v2.x MLLP`, `Raw ASCII/CSV`), cập nhật nóng (`Hot-Reload` 5s) xuống Edge Bridge; cắt bỏ 100% phân đoạn `PID`/`P` (Zero-PII) tại PXN; Sandbox `Dry-Run` chỉ dành cho `LAB_ADMIN`.
- **Tab 3 — Agent Cục bộ, `Device Token` & Hộp đen Ngoại tuyến:** Tải Static Binary `vietqora-edge-bridge` (Windows Service / Linux `systemd`), quản lý `Ed25519 Signed Device Token` (Cấp/Quay vòng/Thu hồi), hộp đen `SQLite WAL` chống mất dữ liệu khi rớt Internet (`0` bản tin thất thoát).

---

## 3.6. `MOD-011` (`/eqa`) — Ngoại kiểm EQA (`ISO 13528` & `XN.QTQL.016-BM.01`) `[LOCKED]`

- **Kiến trúc Đa Trung tâm (`Provider Profiles`):** Hỗ trợ `VEQAS`, `TT Kiểm chuẩn HN`, `RIQAS`, `CAP`, `Bio-Rad`... với phương pháp thống kê ($\sigma_p$, `SDPA`, `Z-score`, `SDI`, `%Bias`, $E_n$, định tính/hình thái) và mẫu OCR trích xuất riêng từng trung tâm.
- **4 Tab Nghiệp vụ:**
  1. *Lịch & Đợt mẫu:* Quản lý 3 cấp (Chương trình $\rightarrow$ Đợt $\rightarrow$ Kết quả); lập lịch 2 chế độ (thủ công + đọc tự động PDF/Ảnh có bảng xác nhận); nhắc hạn $\le 5$ ngày & $\le 1$ ngày.
  2. *Nhập KQ & Đánh giá 2 Giai đoạn:* Giai đoạn A (Nộp KQ) $\rightarrow$ Giai đoạn B (Đánh giá Báo cáo 2 tầng: *Tất cả phương pháp* & *Nhóm cùng thiết bị*); nút `[+ Lập SKPH / CAPA]` cho chỉ tiêu `Không phù hợp`.
  3. *Phiếu Xem xét EQAS (`XN.QTQL.016-BM.01`):* QA xem xét $\rightarrow$ Trưởng khoa Phê duyệt & Khóa đợt bất biến, xuất PDF chân trang động.
  4. *4 Biểu đồ Phân tích (`Apache ECharts`):* Shewhart, Z-score theo mức nồng độ, J-chart đa thông số ($-8$ đến $+8$), Tương quan & Vị trí nhóm.
- **4 Vị trí Lưu trữ Tài liệu (`PDF`, `Word`, `Hình ảnh`):** (1) Thông báo & Hướng dẫn hoàn nguyên, (2) Phiếu điền trả KQ Giai đoạn A, (3) Báo cáo Peer Group Giai đoạn B, (4) Hồ sơ xem xét `XN.QTQL.016-BM.01` & minh chứng khắc phục; đóng gói 1 chạm `.zip` và khóa bất biến kèm `SHA-256`.

---

## 3.7. `MOD-012` (`/capa`) — Quản lý Sự cố & SKPH / CAPA (`XN.QTQL.025-BM.01`) `[LOCKED]`

- **7 Nguồn Tiếp nhận:** IQC, EQA, Thiết bị, Kho FEFO, Tiền–Trong–Sau phân tích, Phản ánh Lâm sàng/2429-BYT, An toàn sinh học/Khác.
- **2 Chế độ Xem:** `Bảng tổng hợp` (xuất Sổ SKPH năm) và `Kanban 5 cột` (`1. Mới phát hiện` $\rightarrow$ `2. Phân tích & Lập KH` $\rightarrow$ `3. Đang thực hiện` $\rightarrow$ `4. Chờ đánh giá hiệu quả` $\rightarrow$ `5. Đã đóng`).
- **Biểu mẫu Chuẩn `XN.QTQL.025-BM.01` & Công cụ Phân tích:** Mã `SKPH-YYYY-NNN`; Phần A (Mô tả & Xử lý tức thời) + Phần B (Phân tích gốc rễ tích hợp khung **`5-Why`** & **`Xương cá 5M`**, danh sách đa dòng Hành động `[KHẮC PHỤC]` / `[PHÒNG NGỪA]`, Phê duyệt thực hiện, Đánh giá hiệu quả `Đạt`/`Không đạt` + nút mở phiếu nối tiếp, Đánh giá không lặp lại); xuất **PDF chuẩn 2 trang (`typst`)**.
- **Hệ thống Lưu trữ Bằng chứng Đúng 5 Vị trí (Không bắt buộc tệp):** **Không chặn** hoàn thành hành động hay chuyển bước Kanban nếu không có tệp; nhưng mọi tệp tải lên (`PDF/Word/Excel/Ảnh`) được gắn đúng 5 vị trí: *(1) Phần A Sự cố*, *(2) Phần B.1 Phân tích NN*, *(3) Gắn riêng cho TỪNG dòng Hành động KP/PN*, *(4) Phần B.4–B.5 Hiệu quả*, *(5) Bản scan ký tươi*. Đóng gói `.zip` 5 thư mục con và khóa bất biến sau khi đóng phiếu.

---

## 3.8. `MOD-002` (`/validation`) — Xác nhận Giá trị Sử dụng Phương pháp, Sinh phẩm & Hóa chất `[LOCKED]`

- **02 Trụ cột Song song & Kiến trúc Plugin Mở rộng Vô hạn (`ProtocolRegistry`):** Lưu trữ đa hình bất biến (`PostgreSQL JSONB` + `protocol_version` + `SHA-256`); bổ sung phương pháp mới thứ `23`, `24`... chỉ cần nạp thêm Plugin mà không sửa cấu trúc CSDL hay làm sai lệch hồ sơ cũ.
- **Khung Bố cục Dọc Chuẩn 9 Khối (Bắt buộc cho cả 22 phương pháp & Plugin mới):**
  1. *Khối 1:* Thanh Hồ sơ (`Dossier`), Lưới thẻ 3 nhóm phương pháp, nút `Chốt & Ký duyệt`, `Kiểm tra mã (SHA-256)`, `Xuất PDF/Excel/.zip` và liên kết Kho.
  2. *Khối 2:* Tiêu đề phương pháp & 4 nút thao tác nhanh (`[Kéo từ LIS/IQC]`, `[Dán Excel]`, `[Nạp dữ liệu ví dụ]`, `[Xóa trắng]`).
  3. *Khối 3:* Hướng dẫn Chuẩn bị Mẫu Chuyên sâu (`Accordion` dẫn chiếu `§` CLSI/ISO + *Nguyên tắc chung* + *Hồ sơ cần lưu*).
  4. *Khối 4:* Thanh `▶ Video hướng dẫn` quản trị động trong CSDL.
  5. *Khối 5:* Dải Cảnh báo Dữ liệu Ví dụ (**khóa cứng nút `[Chốt hồ sơ]`** khi đang chứa dữ liệu mẫu).
  6. *Khối 6:* Dải Liên kết Chéo Liên mục (`Cross-Module Check` trong cùng Hồ sơ) & nút kéo tự động `u_Rw` từ `/iqc` + `u_bias` từ `/eqa` cho mục `MU`.
  7. *Khối 7:* Khối `| Thông tin` & tham số thống kê đặc thù.
  8. *Khối 8:* Khối `| Tổng hợp kết quả` đa mức/đa nhóm.
  9. *Khối 9:* Thân nhập liệu chi tiết (4 kiểu bố cục chuẩn: *Tab 2 cột*, *Cột song song*, *Bảng dài + Cặp biểu đồ*, *Đa khối xếp dọc*), bảng thống kê trung gian, biểu đồ `Apache ECharts` và ngăn **`| Bằng chứng đính kèm mục này`** (tùy chọn tệp, lưu đúng vị trí).
- **Trọn bộ 22 Phương pháp Chuẩn (3 Nhóm):**
  - **Nhóm A (8 Chuẩn Lõi ISO 15189 & 2429-BYT):** `01. CLSI EP15-A3` · `02. ISO/TS 20914 / EP29-A / Nordtest (MU)` · `03. CLSI EP06 Ed2 (WLS)` · `04. CLSI EP28-A3c (2 lượt + Dot Plot)` · `05. CLSI EP17-A2 (LoB-LoD-LoQ)` · `06. CLSI EP12 Ed3 / 2429-BYT (6a 2×2 + 6b C5–C95/Probit + 6c Đổi lô Fisher)` · `07. CLSI EP09 Ed3 (Passing-Bablok/Deming/Bland-Altman)` · `08. CLSI EP26 Ed2 / EP31-A-IR`.
  - **Nhóm B (8 Mở rộng Phương pháp):** `09. EP05-A3` · `10. EP07/EP37 (HIL & Recovery)` · `11. EP10-A3` · `12. Broughton/IUPAC (Carry-over)` · `13. EP21 Ed2 (TAE)` · `14. EP24-A2 (ROC)` · `15. EP34 (Pha loãng mở rộng)` · `16. EP35/EP25 (Ống mẫu & Ổn định mẫu)`.
  - **Nhóm C (6 Sinh phẩm & Hóa chất 2429-BYT):** `17. EP26-A Lô HC định lượng` · `18. EP12 Test nhanh / Que thử IVD` · `19. EP25-A Ổn định HC mở nắp` · `20. ISO 11133 / M22 Môi trường Vi sinh` · `21. CLSI M100 Đĩa kháng sinh & AST` · `22. CLSI MM03 / EP17 Sinh phẩm PCR`.
- **7 Mẫu Hồ sơ Chuẩn & Tự động hóa Kho:** Chốt hồ sơ **`ĐẠT`** tự động mở khóa Lô Kho (`MOD-014`) sang `ĐÃ NGHIỆM THU`; **`KHÔNG ĐẠT`** tự `CÁCH LY LÔ` & mở `SKPH` (`MOD-012`).

---

## 3.9. `MOD-004` (`/iso-2429`) — Tủ Hồ sơ 2429-BYT theo Năm — 12 Ngăn Chuyên biệt `[LOCKED]`

- **Kiến trúc "Tủ Hồ sơ theo Năm — 12 Ngăn":** Mỗi năm tài chính (`fiscal_year`) là 01 tủ độc lập gồm 12 Ngăn tương ứng 12 Chương chuẩn QĐ 2429/QĐ-BYT (**169 Tiêu chí · 226 Tiểu mục · 268 Điểm tối đa · 15 tiêu chí `1*` · 18 tiêu chí `3*`**). Mỗi tiêu chí lưu đồng thời 3 nguồn: *Tệp minh chứng S3 (`PDF/Word/Excel/Ảnh`)*, *SOP/Biểu mẫu đồng bộ 2 chiều từ `/documents`*, và *Bằng chứng sống tự động lọc đúng năm từ 17 phân hệ*.
- **Phân quyền 2 Cấp bậc (Đồng bộ `MOD-017`):**
  - *Cấp 1 (Quản trị & Cập nhật):* `LAB_ADMIN` (toàn quyền 12 ngăn) & Nhân viên được chỉ định (toàn bộ 12 ngăn hoặc chọn riêng từng ngăn chương). Riêng `Chốt & Khóa Tủ Năm` chỉ mở cho `LAB_ADMIN` / `TRUONG_KHOA`.
  - *Cấp 2 (Chỉ Xem & Chế độ Đoàn Kiểm tra `Inspector View`):* Thành viên còn lại & `VIEWER` khóa chỉ đọc 2 lớp (UI + API `403`), xem trực tiếp mọi tài liệu/SOP/liên kết sống qua Split-View.
- **Công thức Chấm điểm & Xếp 6 Mức Chuẩn `công cụ chấm điểm 2429.xlsx`:** `Đ` (100%), `MP` ($\frac{1}{2}$ điểm khi $\ge 50\%$ tiểu mục đạt), `K` (`0`), `KAD` (trừ khỏi mẫu số $268$). Xếp 6 mức (*Chưa xếp mức* $\rightarrow$ *Mức 5*) xét đồng thời tỷ lệ `%` điểm và điều kiện đủ 100% tiêu chí `1*` / `3*`. Xuất **Excel chuẩn 16 sheet**, hỗ trợ **Import ngược Excel 2429 cũ**, xuất **PDF Tổng kết (`typst`)** và **Tải trọn bộ Tủ Năm (`.zip`)** phân sẵn 12 thư mục.

---

## 3.10. `/documents` — Quản lý Tài liệu, SOP & Biểu mẫu `[LOCKED]`

- **Phân quyền 2 Cấp bậc (Đồng bộ `MOD-017`):**
  - *Cấp 1 (Quản lý & Ban hành):* `LAB_ADMIN` & Nhân viên được chỉ định quản lý 4 tab (*Đang hiệu lực · Soạn thảo/Chờ duyệt · Hết hiệu lực · Hạn rà soát*); riêng `Phê duyệt & Ban hành` chỉ mở cho `TRUONG_KHOA` / `LAB_ADMIN`.
  - *Cấp 2 (Người Xem):* Toàn bộ thành viên còn lại & `VIEWER` **chỉ nhìn thấy bản đang có hiệu lực (`Active`)**, xem trực tiếp kèm dấu kiểm soát (`Controlled Copy Watermark`), tải biểu mẫu gốc và bấm **`[Xác nhận đã đọc]`** (khóa 2 lớp UI + API `403`).
- **Liên kết 2 Chiều với `MOD-004` & `Obsolete Lock`:** Đồng bộ nguồn SOP/BM từ 12 Ngăn 2429-BYT; khi ban hành phiên bản mới (`v2.0`), bản cũ (`v1.0`) tự chuyển sang kho `Hết hiệu lực` đóng dấu chìm đỏ **`HẾT HIỆU LỰC`** (`SHA-256`) và ẩn khỏi Người xem; đẩy mốc rà soát định kỳ (12 tháng) sang `/calendar` (cảnh báo trước 30 ngày) và xuất **Bảng ký nhận phân phối tài liệu**.

---

## 3.11. `MOD-015` (`/calendar`) — Lịch Công việc & Trung tâm Cảnh báo 6 Nguồn `[LOCKED]`

- **6 Nguồn Cảnh báo Tự động:** (1) Thiết bị & Hiệu chuẩn, (2) Kho FEFO & Lô QC, (3) Nội kiểm IQC (`Hard-Lock`), (4) Cầu nối LIS (mất kết nối $>5$p), (5) Ngoại kiểm EQA, (6) SKPH/CAPA & XNGTSD. Cảnh báo **`Hard-Lock`** và **`Quá hạn`** khóa nút tắt tay, chỉ tự đóng khi xử lý xong tại nguồn.
- **4 Tab Chức năng & 6 Năng lực Chuyên sâu:**
  1. *Tab 1 (Alert Center):* Đồng bộ SSE lên Chuông Header, **Gom nhóm cảnh báo lặp (`Deduplication`)** và **Ma trận Leo thang 3 Tầng (`KTV` $\rightarrow$ `QA` $\rightarrow$ `Trưởng khoa`)**.
  2. *Tab 2 (Lịch Đa chế độ `Tháng`/`Tuần`/`Việc của tôi` + Sự kiện Nội bộ + Bàn giao Ca):* Sự kiện lặp kèm minh chứng tùy chọn; **Sổ Bàn giao Ca trực (`Shift Handover`)** tự gom máy `Hard-Lock` & tồn đọng ca trước; đồng bộ **`.ics`** & in PDF Lịch Tháng.
  3. *Tab 3 (Kế hoạch Chất lượng 12 Tháng — Gantt):* Trưởng khoa ký duyệt Kế hoạch Năm & xuất PDF/Excel.
  4. *Tab 4 (Cấu hình Kênh & Ủy quyền):* Bật/tắt **`Email`**, **`Zalo OA`**, **`Telegram`**; **Giờ im lặng (`Quiet Hours`) & Bản tin sáng (`07:30 Daily Digest`)** (mức Đỏ luôn báo tức thời); **Ủy quyền Nghỉ phép (`Out-of-Office Delegation`)**.

---

## 3.12. `MOD-016` (`/reports`) — Báo cáo BI & Phân tích Tổng hợp Toàn hệ thống `[LOCKED]`

- **6 Trụ cột Chỉ số Chất lượng (`Executive QIs` — ISO 15189):** IQC & Six Sigma, EQA, SKPH/CAPA, Thiết bị (`Uptime/MTBF/MTTR`), Kho FEFO & Tài chính *(ẩn tiền tệ nếu không có Flag)*, XNGTSD & Cảnh báo/LIS.
- **Kho Báo cáo Chuyên sâu Phủ kín 18 Phân hệ (5 Cụm):** *(1) Nội–Ngoại kiểm* (Heatmap Six Sigma, lỗi Westgard, kiểm toán Hard-Lock/loại trừ điểm, tương đồng đa máy, J-Chart); *(2) Thiết bị, Kho & LIS* (Uptime, hao hụt FEFO, chứng nhận lọc 100% PII); *(3) QLCL, XNGTSD & 2429* (Độ phủ XNGTSD, xu hướng MU, Pareto 5M SKPH, Radar 12 Chương); *(4) Vận hành & An ninh* (Alert SLA, Audit compliance, **Đối sánh Đa Lab cho `SUPER_ADMIN`**); *(5) Thư viện Tri thức* (Báo cáo Đào tạo Liên tục `CME`).
- **4 Tab Chức năng:** Tổng quan QIs + Phân tích tương quan xuyên phân hệ + `Click-to-Drilldown`; Kho Báo cáo 18 Phân hệ (`PDF/Excel/CSV`); **Xuất 1 chạm Gói Xem xét của Lãnh đạo (`Management Review Pack`)** + Trình tạo báo cáo tùy biến + Chốt hồ sơ kỳ bất biến (`SHA-256`); Lập lịch gửi báo cáo tự động (`Email/Zalo/Telegram`).

---

## 3.13. `MOD-005` – `MOD-010` — Nhóm Thư viện & Tri thức `[LOCKED]`

- **Kiến trúc 2 Khu vực & 2 Tầng Dữ liệu:**
  - *Phần 1 — Không gian Xem & Học tập (`Knowledge Portal`):* 100% thành viên Lab xem, tìm kiếm tiếng Việt không dấu (`<100ms`), tự luyện và bấm `[Xác nhận đã đọc]`; ẩn hoàn toàn nút ghi.
  - *Phần 2 — Xưởng Biên tập (`Content Studio`):* Chỉ mở 2 lớp (UI + API) cho **`LAB_ADMIN`** và **Thành viên được chỉ định** trong `MOD-017` (toàn bộ 6 phân hệ hoặc từng phân hệ riêng); vòng đời `Draft` $\rightarrow$ `Pending` *(tùy chọn)* $\rightarrow$ `Published` $\rightarrow$ `Archived`.
  - *2 Tầng Dữ liệu:* Kho Chuẩn Hệ thống (`Global` — chỉ xem, bật/tắt bởi `LAB_ADMIN`) + Kho Nội bộ Lab (`tenant_id`).
- **6 Phân hệ Chuyên biệt:** `MOD-005` (`/slides` — Tiêu bản zoom sâu, cắm ghim `(x,y)`, Tự luyện chấm điểm) · `MOD-006` (`/test-library` — 7 mục lâm sàng liên kết `/catalogs`) · `MOD-007` (`/3d-simulation` — WebGL `.glb/.gltf` xoay 360° + Hotspots) · `MOD-008` (`/regulations` — Văn bản pháp quy + Xác nhận đọc) · `MOD-009` (`/news` — Tin tức) · `MOD-010` (`/articles` — Bài viết chuyên môn + Xác nhận đọc). Toàn bộ dữ liệu đọc & tự luyện đổ về Cụm 5 (`CME`) của `MOD-016`.

---

## 3.14. `MOD-017` (`/system-admin`) & `MOD-018` (`/audit-logs`) — Quản trị Hệ thống & Nhật ký Kiểm toán `[LOCKED]`

- **`MOD-017` (`/system-admin` — 4 Tab):**
  1. *Nhân sự & Phân quyền 2 lớp:* Quản lý vai trò RBAC + 7 Cờ quyền nhạy cảm + Phân quyền theo phạm vi (`scoped_permissions`), lưu ảnh chữ ký nháy PNG, **Soft Lock nhân sự nghỉ việc** (thu hồi JWT tức thời nhưng giữ nguyên lịch sử chữ ký).
  2. *Cấu hình Lab & Bảo mật:* Tên BV/Khoa, Logo, chân trang Mã biểu mẫu SOP động in lên mọi PDF `typst`, Auto-Lock 30p, bắt buộc 2FA, chính sách mật khẩu `Argon2id`.
  3. *Sao lưu & Khôi phục:* Tự động 02:00 mỗi đêm (PostgreSQL + S3, mã hóa **AES-256** + `SHA-256`), lưu giữ `30 ngày / 12 tháng / 05 năm`, tải gói `.zip` ngoại tuyến.
  4. *Quản trị Đa Lab (`SUPER_ADMIN`):* Khởi tạo/gia hạn/tạm ngưng Lab, cấp gói mô-đun & hạn mức S3.
- **`MOD-018` (`/audit-logs` — Bất biến `Append-Only` + `SHA-256 Hash Chain`):**
  - Bảo vệ bằng **PostgreSQL Rule chặn tuyệt đối `UPDATE` và `DELETE`** đối với mọi vai trò (kể cả `SUPER_ADMIN`).
  - Chuỗi băm mật mã $H_n = \text{SHA256}(H_{n-1} \parallel \text{timestamp} \parallel \text{actor} \parallel \text{action} \parallel \text{before\_json} \parallel \text{after\_json})$ kèm nút `[Kiểm tra lại chuỗi băm]`, Drawer đối chiếu `Before / After (JSON Diff)`, bộ lọc 8 nhóm hành động nhạy cảm và xuất Biên bản Kiểm toán (`PDF/Excel`).

---

# PHẦN IV — MÔ HÌNH DỮ LIỆU RUST, SƠ ĐỒ CSDL POSTGRESQL RLS & HỢP ĐỒNG API

## 4.1. Thực thể Dữ liệu Rust Chuẩn hóa (`crates/vietqora-domain`)

```rust
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectionType {
    TcpIp { ip: String, port: u16 },
    Serial { port_name: String, baud_rate: u32, data_bits: u8, parity: String },
    File { path: String },
    None,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "device_status", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceStatus { Active, Maintenance, Broken, Retired }

#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct Device {
    pub id: Uuid,
    pub tenant_id: Uuid,                  // Cưỡng chế PostgreSQL RLS
    pub code: String,                     // AU480, XN-1000, PIP-01...
    pub name: String,
    pub department: String,
    pub model: String,
    pub protocol: String,                 // ASTM_1394, HL7_V2, RAW_ASCII
    pub connection_config: sqlx::types::Json<ConnectionType>,
    pub maintenance_interval_days: u32,
    pub last_maintenance_date: Option<NaiveDate>,
    pub status: DeviceStatus,
    pub is_deleted: bool,
    pub version: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "inv_tx_type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InventoryTransactionType { Import, Export, OpenVial, Discard, Adjust }

#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct QCLot {
    pub id: Uuid, pub tenant_id: Uuid,
    pub lot_number: String, pub name: String, pub department: String, pub level: String,
    pub closed_expiry_date: NaiveDate, pub open_date: Option<NaiveDate>, pub open_expiry_date: Option<NaiveDate>,
    pub is_active: bool, pub is_deleted: bool, pub version: i64,
}
```

## 4.2. Lược đồ Cơ sở dữ liệu PostgreSQL (43 Bảng & Core SQL Schema + RLS — Supabase Hybrid)

Mọi bảng nghiệp vụ chứa `tenant_id UUID NOT NULL REFERENCES tenants(id)` (riêng `knowledge_items` cho phép `tenant_id IS NULL` đối với kho chuẩn Global và `auth_sessions_log` cho phép `NULL` với sự kiện toàn cục). Migration được quản lý tại `supabase/migrations/` (cục bộ `http://127.0.0.1:54321`, DB `127.0.0.1:54322`); `public.users.id` tham chiếu `1-to-1` sang `auth.users(id)` của Supabase Auth. Axum Middleware mở transaction qua `TenantTx`, hạ quyền về role `vietqora_api` (`NOBYPASSRLS`) và chạy `SET LOCAL app.current_tenant_id = '<uuid>';`, PostgreSQL RLS lọc tự động mọi truy vấn.

```sql
-- 1. TENANTS, USERS, RBAC & PERMISSION FLAGS (Trang 00, MOD-017 — Supabase Auth Hybrid)
CREATE TABLE tenants (
    id UUID PRIMARY KEY,
    code VARCHAR(32) UNIQUE NOT NULL,
    name TEXT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING', -- PENDING, APPROVED, REJECTED, ACTIVE, SUSPENDED
    enabled_modules TEXT[] NOT NULL,
    storage_quota_gb INT NOT NULL DEFAULT 50,
    settings_json JSONB NOT NULL DEFAULT '{}'::jsonb, -- Logo, Footer SOP, Auto-Lock 30p, Quiet Hours
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE users (
    id UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE RESTRICT, -- Liên kết 1-to-1 Supabase Auth
    tenant_id UUID NOT NULL REFERENCES tenants(id),
    email VARCHAR(255) NOT NULL,
    employee_code VARCHAR(64),                        -- Phục vụ đăng nhập kép Email / Mã NV
    full_name TEXT NOT NULL,
    role VARCHAR(32) NOT NULL,                        -- SUPER_ADMIN, LAB_ADMIN, TRUONG_KHOA, QA, LAB_STAFF, VIEWER
    permission_flags TEXT[] NOT NULL DEFAULT '{}',    -- 7 Permission Flags
    scoped_permissions JSONB NOT NULL DEFAULT '{}',   -- {"iso2429_chapters": [1..12], "knowledge_mods": ["MOD-005"], "documents_editor": true}
    signature_s3_key TEXT,
    totp_secret_enc TEXT,
    failed_login_attempts INT NOT NULL DEFAULT 0,     -- Chống dò mật khẩu: 5 lần/1p, 11 lần/30p
    locked_until TIMESTAMPTZ,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE(tenant_id, email),
    UNIQUE(tenant_id, employee_code)
);

-- 2. THIẾT BỊ, KHO FEFO & DANH MỤC (MOD-014, MOD-003-CAT)
CREATE TABLE equipment (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    code VARCHAR(64) NOT NULL, name TEXT NOT NULL, group_type VARCHAR(32) NOT NULL,
    status VARCHAR(20) NOT NULL, next_calibration_date DATE, lis_driver_profile JSONB
);

CREATE TABLE inventory_lots (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    item_name TEXT NOT NULL, lot_number VARCHAR(64) NOT NULL,
    expiry_date DATE NOT NULL, open_vial_days INT,
    qty_on_hand NUMERIC(12,2) NOT NULL, unit_price NUMERIC(14,2), -- Ẩn với vai trò không có Flag tài chính
    qc_status VARCHAR(24) NOT NULL DEFAULT 'PENDING_ACCEPTANCE'   -- PENDING_ACCEPTANCE, ACCEPTED, QUARANTINED
);

CREATE TABLE test_catalogs (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    code VARCHAR(32) NOT NULL, name TEXT NOT NULL, unit VARCHAR(32),
    tea_percent DOUBLE PRECISION, ref_range_json JSONB
);

-- 3. NỘI KIỂM IQC, CẦU NỐI LIS & NGOẠI KIỂM EQA (MOD-003, MOD-013, MOD-011)
CREATE TABLE iqc_runs (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    equipment_id UUID NOT NULL, test_id UUID NOT NULL, qc_lot_id UUID NOT NULL,
    level_no SMALLINT NOT NULL, value DOUBLE PRECISION NOT NULL,
    z_score DOUBLE PRECISION, westgard_rules TEXT[], status VARCHAR(16) NOT NULL,
    is_hard_locked BOOLEAN NOT NULL DEFAULT false, source VARCHAR(16) NOT NULL,
    measured_at TIMESTAMPTZ NOT NULL, month_locked_at TIMESTAMPTZ
);

CREATE TABLE eqa_rounds (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    program_name TEXT NOT NULL, round_code VARCHAR(64) NOT NULL, due_date DATE NOT NULL,
    phase VARCHAR(16) NOT NULL, results_json JSONB NOT NULL, review_form_json JSONB
);

-- 4. SỰ CỐ & SKPH / CAPA (MOD-012)
CREATE TABLE capa_tickets (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    ticket_code VARCHAR(32) NOT NULL, source_type VARCHAR(32) NOT NULL, source_ref_id UUID,
    status VARCHAR(24) NOT NULL, part_a_json JSONB NOT NULL, part_b_root_cause_json JSONB,
    effectiveness_status VARCHAR(20), closed_at TIMESTAMPTZ
);

CREATE TABLE capa_actions (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    capa_id UUID NOT NULL REFERENCES capa_tickets(id),
    action_type VARCHAR(16) NOT NULL, description TEXT NOT NULL,
    assignee_id UUID, due_date DATE, completed_at TIMESTAMPTZ
);

-- 5. XÁC NHẬN PHƯƠNG PHÁP, SINH PHẨM & HÓA CHẤT — ĐA HÌNH PLUGIN (MOD-002)
CREATE TABLE validation_dossiers (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    dossier_code VARCHAR(64) NOT NULL, target_type VARCHAR(24) NOT NULL,
    equipment_id UUID, test_id UUID, inventory_lot_id UUID,
    template_code VARCHAR(32), status VARCHAR(20) NOT NULL DEFAULT 'DRAFT',
    integrity_hash CHAR(64), approved_by UUID, approved_at TIMESTAMPTZ
);

CREATE TABLE validation_studies (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    dossier_id UUID NOT NULL REFERENCES validation_dossiers(id),
    protocol_code VARCHAR(32) NOT NULL, protocol_version VARCHAR(16) NOT NULL,
    is_sample_data BOOLEAN NOT NULL DEFAULT false,
    input_payload JSONB NOT NULL, result_payload JSONB NOT NULL, verdict VARCHAR(24)
);

-- 6. TỦ HỒ SƠ 2429-BYT THEO NĂM & QUẢN LÝ SOP (MOD-004, /documents)
CREATE TABLE iso2429_cabinets (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    fiscal_year INT NOT NULL, lab_info_json JSONB NOT NULL DEFAULT '{}',
    total_score NUMERIC(6,2), applied_max_score NUMERIC(6,2), achieved_level SMALLINT,
    status VARCHAR(16) NOT NULL DEFAULT 'OPEN', integrity_hash CHAR(64),
    UNIQUE(tenant_id, fiscal_year)
);

CREATE TABLE iso2429_evaluations (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    cabinet_id UUID NOT NULL REFERENCES iso2429_cabinets(id),
    chapter_no SMALLINT NOT NULL, criterion_code VARCHAR(16) NOT NULL,
    status VARCHAR(8), sub_items_json JSONB, score NUMERIC(4,2), comment TEXT,
    live_links_json JSONB NOT NULL DEFAULT '[]'
);

CREATE TABLE sop_documents (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    doc_code VARCHAR(64) NOT NULL, title TEXT NOT NULL, category VARCHAR(16) NOT NULL,
    version VARCHAR(16) NOT NULL, status VARCHAR(20) NOT NULL,
    effective_date DATE, next_review_date DATE, iso2429_criteria TEXT[],
    s3_key TEXT NOT NULL, sha256 CHAR(64) NOT NULL
);

CREATE TABLE document_acknowledgements (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    target_type VARCHAR(16) NOT NULL, target_id UUID NOT NULL, user_id UUID NOT NULL,
    acknowledged_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(target_type, target_id, user_id)
);

-- 7. LỊCH, CẢNH BÁO 6 NGUỒN, THƯ VIỆN TRI THỨC & KHO TỆP ĐA NĂNG (MOD-015, MOD-005..010)
CREATE TABLE alerts (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    source_module VARCHAR(24) NOT NULL, severity VARCHAR(12) NOT NULL,
    is_non_dismissible BOOLEAN NOT NULL DEFAULT false, escalation_level SMALLINT NOT NULL DEFAULT 1,
    dedup_key VARCHAR(128), occurrence_count INT NOT NULL DEFAULT 1,
    payload_json JSONB NOT NULL, resolved_at TIMESTAMPTZ
);

CREATE TABLE knowledge_items (
    id UUID PRIMARY KEY, tenant_id UUID, -- NULL = Global; NOT NULL = Nội bộ Lab
    module_code VARCHAR(16) NOT NULL, title TEXT NOT NULL, status VARCHAR(16) NOT NULL,
    is_pinned BOOLEAN NOT NULL DEFAULT false, require_ack BOOLEAN NOT NULL DEFAULT false,
    content_json JSONB NOT NULL, created_by UUID NOT NULL, published_at TIMESTAMPTZ
);

CREATE TABLE evidence_files (
    id UUID PRIMARY KEY, tenant_id UUID NOT NULL,
    owner_module VARCHAR(24) NOT NULL, owner_id UUID NOT NULL,
    file_name TEXT NOT NULL, mime_type VARCHAR(128) NOT NULL,
    s3_key TEXT NOT NULL, sha256 CHAR(64) NOT NULL,
    uploaded_by UUID NOT NULL, uploaded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    is_locked BOOLEAN NOT NULL DEFAULT false
);

-- 8. NHẬT KÝ KIỂM TOÁN BẤT BIẾN (MOD-018 — APPEND-ONLY + HASH CHAIN)
CREATE TABLE audit_logs (
    id BIGSERIAL PRIMARY KEY, tenant_id UUID NOT NULL,
    actor_id UUID NOT NULL, module_code VARCHAR(24) NOT NULL,
    action VARCHAR(64) NOT NULL, is_high_risk BOOLEAN NOT NULL DEFAULT false,
    before_json JSONB, after_json JSONB, reason TEXT, ip_addr INET,
    prev_hash CHAR(64) NOT NULL, current_hash CHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE RULE audit_logs_no_update AS ON UPDATE TO audit_logs DO INSTEAD NOTHING;
CREATE RULE audit_logs_no_delete AS ON DELETE TO audit_logs DO INSTEAD NOTHING;
```

## 4.3. Hợp đồng API RESTful & Realtime (`Axum /api/v1` — Supabase Auth & Storage Hybrid)

- **Xác thực Supabase Auth Hybrid:** `POST /api/v1/auth/login` (của `vietqora-api`) nhận định danh kép Email hoặc Mã NV (`employee_code`), kiểm tra khóa chống dò 5 lần/1p & 11 lần/30p trên `public.users`, ủy nhiệm xác thực mật khẩu qua Supabase Auth GoTrue và trả JWT (xác minh tại middleware bằng Supabase **JWKS**) kèm cookie `HttpOnly; Secure; SameSite=Strict` + trạng thái TOTP 2FA & Auto-Lock 30p. Edge Bridge dùng `Ed25519 Signed Device Token`.
- **Tải tệp Supabase Storage S3-compatible (2 bước bảo mật):** `POST /api/v1/files/presign` kiểm tra quyền 2 lớp (chặn `403` với `VIEWER`/Cấp 2), tạo bản ghi `evidence_files (PENDING_UPLOAD)` và cấp Presigned PUT URL theo prefix `{tenant_id}/{module}/{owner_id}/...` $\rightarrow$ Client tải trực tiếp lên Supabase Storage S3 $\rightarrow$ `POST /api/v1/files/commit` xác nhận object tồn tại, đối chiếu **`SHA-256`** và chuyển `COMMITTED`.
- **Các Nhóm Endpoint Trọng yếu:**
  - *Auth & Tenant:* `POST /auth/login`, `POST /auth/2fa/verify`, `POST /auth/unlock`, `GET /super/labs`
  - *Dashboard & SSE:* `GET /dashboard/summary`, `GET /events/stream` *(SSE)*
  - *Equipment & Kho:* `CRUD /equipment`, `POST /inventory/lots/issue-fefo`, `POST /inventory/lots/{id}/accept`
  - *IQC & LIS Bridge:* `POST /iqc/runs`, `POST /iqc/hard-lock/unlock`, `POST /iqc/months/lock`, `POST /lis/ingest`
  - *EQA & CAPA:* `POST /eqa/rounds/{id}/submit`, `GET /eqa/rounds/{id}/pdf`, `CRUD /capa`, `GET /capa/{id}/export-zip`
  - *Validation Plugin:* `GET /validation/protocols`, `POST /validation/studies/compute`, `POST /validation/mu/pull-iqc-eqa`, `POST /validation/dossiers/{id}/lock`
  - *2429-BYT & SOP:* `GET /iso2429/cabinets/{year}`, `PATCH /iso2429/evaluations/{id}`, `GET /iso2429/cabinets/{year}/export-xlsx`, `POST /documents/sync-2429`, `POST /documents/{id}/publish`, `POST /documents/{id}/ack`
  - *Calendar, BI, Knowledge & Audit:* `GET /alerts`, `POST /shift-handovers`, `GET /reports/qis`, `POST /reports/management-review/export`, `GET /knowledge/{mod}`, `POST /studio/knowledge/{mod}`, `GET /audit-logs`, `POST /audit-logs/verify-chain`

---

# PHẦN V — LỘ TRÌNH TRIỂN KHAI & TIÊU CHUẨN NGHIỆM THU (5 GIAI ĐOẠN)

| Giai đoạn | Phạm vi bàn giao | Cột mốc Kiểm thử & Nghiệm thu (Definition of Done) |
| :--- | :--- | :--- |
| **Giai đoạn 1: Nền móng & Bảo mật** *(Tuần 1–3)* | • Khởi tạo Cargo Workspace (`vietqora-*` lũy tiến), hạ tầng Supabase Local (PostgreSQL 16/17 + RLS 43 bảng + `pgTAP`, Supabase Auth Hybrid, Supabase Storage S3).<br>• Hoàn thiện `Trang 00` (`/login`, `/register-lab`, `/lab-status`, `/super/labs`), `MOD-017` (RBAC + 7 Flags + Scoped Permissions), `MOD-018` (`Audit Hash Chain`) và khung `App Shell` (`MOD-001`). | • Đạt 100% kiểm thử cách ly `tenant_id` (RLS + `pgTAP`) và chặn `403` cho `VIEWER`.<br>• Kiểm chứng `Audit Hash Chain` bất biến, khóa sai 5/11 lần & `Auto-Lock 30p`. |
| **Giai đoạn 2: Vận hành Lõi IQC – Kho – LIS** *(Tuần 4–7)* | • Hoàn thiện `MOD-014` (Thiết bị & Kho FEFO), `MOD-003-CAT` (Danh mục), `MOD-003` (IQC Westgard + `Hard-Lock` + Six Sigma).<br>• Xây dựng binary `vietqora-edge-bridge` (`MOD-013`) với bộ lọc Zero-PII & SQLite WAL. | • Chạy thực nghiệm kết nối máy XN thật (hoặc `vietqora-lis-sim`) đổ IQC tự động.<br>• Đối chiếu công thức Westgard & Six Sigma chính xác đến `1e-9`. |
| **Giai đoạn 3: EQA, SKPH/CAPA & 22 Chuẩn XNGTSD** *(Tuần 8–12)* | • Hoàn thiện `MOD-011` (EQA + PDF `XN.QTQL.016-BM.01`) và `MOD-012` (SKPH/CAPA + PDF `XN.QTQL.025-BM.01` + `.zip` 5 vị trí).<br>• Xây dựng `ProtocolRegistry` & triển khai trọn bộ **22 phương pháp `MOD-002`** (Nhóm A, B, C) với Khung 9 Khối chuẩn. | • Đối chiếu kết quả 22 chuẩn `vietqora-calc-engine` khớp 100% chuẩn CLSI/ISO.<br>• Kiểm thử luồng khép kín: Kho `CHỜ NGHIỆM THU` $\leftrightarrow$ `MOD-002` $\leftrightarrow$ Mở khóa/Cách ly Kho & Mở `SKPH`. |
| **Giai đoạn 4: Điều phối, BI & Tri thức** *(Tuần 13–16)* | • Hoàn thiện `MOD-015` (Cảnh báo 6 nguồn, Leo thang 3 tầng, Bàn giao ca, Kế hoạch năm), `MOD-016` (Báo cáo BI 18 MOD + Gói Xem xét Lãnh đạo), và `MOD-001` hoàn chỉnh.<br>• Hoàn thiện Nhóm Thư viện & Tri thức (`MOD-005` – `MOD-010`) với 2 khu vực Xem & Content Studio. | • Đo hiệu năng tải `MOD-001` `< 150ms`, RAM tiến trình `vietqora-api` `< 150MB`.<br>• Kiểm thử xuất PDF `typst` và Excel đa sheet không lỗi font tiếng Việt. |
| **Giai đoạn 5: Tủ 2429-BYT, SOP & Go-Live** *(Tuần 17–20)* | • Hoàn thiện `MOD-004` (Tủ Hồ sơ 2429-BYT theo Năm — 12 Ngăn, Import/Export Excel 16 sheet, Chế độ Đoàn Kiểm tra) và `/documents` (SOP, `Obsolete Lock`, Xác nhận đã đọc).<br>• Tổng kiểm thử phân quyền 2 cấp bậc, sao lưu/khôi phục (**Restore Drill 5 chiều**) và triển khai Pilot tại PXN. | • Khớp 100% công thức chấm điểm 169 tiêu chí / 226 tiểu mục / 6 mức chất lượng của `công cụ chấm điểm 2429.xlsx`.<br>• Bàn giao hệ thống vận hành chính thức. |

---
*KẾT THÚC TÀI LIỆU ĐẶC TẢ TỔNG HỢP HOÀN CHỈNH — `VIETQORA_UNIFIED_PLATFORM_V3_0_RS_MASTER_SPEC.md`*