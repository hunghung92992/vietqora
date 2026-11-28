---
name: delegate-agy
description: Giao các tác vụ thi công lặp lại (boilerplate CRUD theo mẫu, component form/bảng React, dữ liệu seed, bổ sung unit test) cho Google Antigravity CLI (agy), sau đó bắt buộc kiểm duyệt git diff và chạy build/test.
---

# Quy trình điều phối Tầng 1 — Google Antigravity (`agy`)

## 1. Phạm vi ĐƯỢC PHÉP giao cho `agy`
- Tạo các handler/route CRUD lặp lại sau khi Claude Code đã chốt 1 phân hệ mẫu chuẩn.
- Dựng khung các trang/form/bảng React + Tailwind + shadcn/ui theo đặc tả trong `docs/reference/UI_UX/`.
- Viết dữ liệu mẫu (`seed.sql`), fixture kiểm thử hoặc bổ sung thêm các test case lặp lại.
- Chuyển đổi kiểu dữ liệu DTO/TypeScript từ schema SQL đã cố định.

## 2. Phạm vi TUYỆT ĐỐI KHÔNG giao cho `agy` (Claude Code tự làm)
- Thiết kế kiến trúc tổng thể, sơ đồ 43 bảng SQL và chính sách **Row Level Security (RLS)**.
- Cơ chế xác thực JWT / Supabase JWKS và phân quyền đa tổ chức (multi-tenant).
- Công thức lõi của **28 phép tính phòng xét nghiệm** trong `crates/calc-engine`.
- Gỡ lỗi phức tạp xuyên tầng hoặc đánh giá bảo mật cuối pha.

## 3. Quy trình thực thi bắt buộc (4 bước)
1. **Kiểm tra cờ lệnh hiện hành:** Trước lần gọi đầu tiên trong phiên, chạy `agy --help` nếu chưa chắc cú pháp truyền prompt không tương tác của phiên bản `agy` hiện tại.
2. **Đóng gói đề bài khép kín:** Lệnh gửi sang `agy` phải ghi rõ:
   - Đường dẫn tệp mẫu chuẩn cần bám theo.
   - Đường dẫn chính xác các tệp được phép tạo hoặc sửa.
   - Ràng buộc từ `docs/WEB_SPEC.md` v2.1 (thuần Rust/TypeScript, tên sản phẩm **VIETQORA**, không đụng `.env`).
3. **Kiểm duyệt bắt buộc sau khi `agy` chạy xong:**
   - Chạy `git status --short` và `git diff` để rà từng thay đổi.
   - Xác nhận không có tệp thừa, không sai tên bảng/cột và không phá quy tắc `CLAUDE.md`.
4. **Cổng biên dịch & kiểm thử:**
   - Backend: `cargo check --workspace && cargo test --workspace`
   - Frontend (nếu sửa `web/`): `npm --prefix web run build`
   - Nếu có lỗi biên dịch hoặc lệch đặc tả, Claude Code trực tiếp sửa dứt điểm trước khi báo hoàn thành.
