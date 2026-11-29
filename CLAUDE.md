# VIETQORA — LUẬT THÉP VẬN HÀNH XƯỞNG AI

## 1. Nguồn chân lý duy nhất (Single Source of Truth)
- Luôn đọc `docs/WEB_SPEC.md` (bản `v2.1`) trước khi thiết kế, viết mã hoặc chỉnh sửa bất kỳ phân hệ nào.
- Đối chiếu chi tiết bảng dữ liệu, quy trình, công thức và giao diện trong `docs/reference/` (`Data_Architecture`, `Evidence`, `Requirements`, `Research`, `UI_UX`, `Workflows`).
- Tuyệt đối **không dùng Python, FastAPI, NumPy, SciPy** và không dùng tên sản phẩm cũ; toàn bộ hệ thống mang tên **VIETQORA**.

## 2. Kiến trúc bắt buộc (Cargo Workspace + Supabase + React)
- `crates/api`: Máy chủ REST API bằng **Rust + Axum + Tokio + Tower + SQLx**, xác thực JWT qua Supabase JWKS.
- `crates/calc-engine`: Toàn bộ **28 phép tính phòng xét nghiệm thuần Rust** (IQC, Westgard, Levey-Jennings, CV, Bias, Sigma, độ không đảm bảo đo...), không gọi script ngoài, bắt buộc có unit test đối chiếu giá trị chuẩn.
- `crates/shared`: Kiểu dữ liệu dùng chung, DTO, validator, mã lỗi chuẩn hóa.
- `supabase/migrations/`: Toàn bộ SQL migration cho **43 bảng dữ liệu**, bắt buộc bật **Row Level Security (RLS)** và chính sách cô lập dữ liệu theo phòng xét nghiệm/tổ chức trên mọi bảng.
- `web/`: Giao diện **React + TypeScript (Vite)** + **Tailwind CSS** + **shadcn/ui** + **Apache ECharts** + **TanStack Query** + **React Hook Form + Zod**.

## 3. Phân tầng Xưởng AI 3 lớp (Claude Code + Antigravity `agy`)

### Tầng 3 — Claude Code (Kiến trúc sư & Kiểm định cuối) — BẮT BUỘC XỬ LÝ TRỰC TIẾP:
- Thiết kế kiến trúc, SQL schema + RLS, `TenantTx`, toàn bộ `crates/calc-engine`.
- Tầng bảo mật: JWKS Verifier, Auth Middleware, RBAC Guard.
- Sửa lỗi biên dịch / lỗi khó, review toàn bộ diff sau mỗi lần `agy` chạy.
- Quyết định thiết kế cuối cùng và viết báo cáo pha.

### Tầng 2 — Google Antigravity `agy` qua skill `delegate-agy` — VIỆC TRUNG BÌNH LẶP LẠI:
- Sinh CRUD boilerplate theo mẫu handler đã chốt (route/handler/repository/DTO).
- Dựng component form/bảng React theo mẫu shadcn/ui đã xác định.
- Viết thêm unit test và dữ liệu seed theo spec đã có.
- Khung integration test cho các module nghiệp vụ.
- **Quy tắc bắt buộc:** Sau mỗi lần `agy` chạy xong, Claude Code phải:
  1. Kiểm tra `git diff` đầy đủ.
  2. Đối chiếu với `docs/WEB_SPEC.md`.
  3. Chạy `cargo check --workspace && cargo test --workspace` và sửa lỗi.

### Tầng 1 — Tự động hóa CI/CD (Các tác vụ hoàn toàn cơ học):
- Chạy `cargo fmt`, `cargo clippy`, `cargo audit`.
- Build artifact, deploy preview, chạy pgTAP trên migration mới.
- Không yêu cầu phán đoán; thực hiện theo lệnh cố định trong CI pipeline.

### Ma trận phân loại tác vụ:
| Loại tác vụ | Giao cho |
|---|---|
| Kiến trúc, bảo mật, auth, calc-engine | Tầng 3 (Claude) |
| CRUD boilerplate, test seed, form/bảng | Tầng 2 (`agy`) |
| fmt/lint/audit/deploy | Tầng 1 (CI) |

## 4. Quy tắc sử dụng MCP & Plugin đã cài
- **Context7 MCP:** Tra cứu tài liệu phiên bản mới nhất của Axum, SQLx, React, Vite, shadcn/ui, Apache ECharts trước khi viết code — không đoán API cũ.
- **Supabase MCP:** Kiểm tra trực tiếp bảng, cột, migration và chính sách RLS trên cụm Supabase cục bộ (`http://127.0.0.1:54321`).
- **Superpowers:** Luôn lập kế hoạch rõ ràng, làm theo từng pha nhỏ và tuân thủ TDD với các hàm tính toán.
- **Taste Skill & Modern Web Guidance:** Thiết kế giao diện y khoa/SaaS sạch, rõ thứ bậc thị giác, mật độ dữ liệu hợp lý, hỗ trợ tiếng Việt có dấu chuẩn xác.
- **Playwright MCP & Chrome DevTools MCP:** Mở trình duyệt kiểm chứng luồng người dùng thực tế, xác nhận không có lỗi Console và không có lỗi Network 4xx/5xx.
- **Claude-BugHunter & `cargo audit`:** Rà soát lỗ hổng bảo mật, phân quyền và rò rỉ dữ liệu đa tổ chức trước khi chốt mỗi pha.

## 5. Cổng chất lượng & An toàn bắt buộc
- Không bao giờ đọc, in hoặc hardcode bí mật trong `.env`; chỉ đọc tên biến từ `.env.example`.
- Không tự nhận "đã xong" nếu chưa chạy thành công:
  - Backend: `cargo check --workspace && cargo test --workspace`
  - Frontend (khi đã khởi tạo `web/`): `npm --prefix web run build`
  - Database: `npx supabase db reset` chạy sạch từ đầu không lỗi.
- Mỗi pha hoàn thành cần báo cáo ngắn gọn: danh sách tệp thay đổi, kết quả chạy test/build và đề xuất bước tiếp theo để người dùng xác nhận trước khi sang pha mới.
