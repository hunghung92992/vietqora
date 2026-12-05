---
name: vietqora-docx-export
description: Quy chuẩn bắt buộc khi thiết kế, chỉnh sửa hoặc kiểm thử tính năng xuất biểu mẫu Word (.docx) từ file mẫu gốc trong dự án VIETQORA (MOD-011, MOD-014, MOD-004, MOD-015).
---

# Quy chuẩn xuất biểu mẫu Word (.docx) cho VIETQORA

1. **Đọc XML mẫu gốc trước khi viết code:**
   - Giải nén tệp `.docx` gốc trong `docs/templates/` để lấy chính xác khổ giấy (`w:pgSz`), hướng giấy (`landscape`/`portrait`), lề trang (`w:pgMar`), độ rộng cột (`w:tblGrid`/`w:tcW`), kiểu viền bảng, cỡ chữ và khung Header/Footer.
   - Không tạo trang trắng dư cuối tài liệu; tự làm sạch lỗi chính tả rõ ràng của bản gốc nếu được yêu cầu.

2. **Kỹ thuật tạo tệp phía Client (`docx`):**
   - Bắt buộc lazy import `await import("docx")` để tách chunk riêng, không làm phình bundle chính.
   - Phông chữ mặc định: **Times New Roman**; ký hiệu checkbox dùng `Segoe UI Symbol` (`` / ``).
   - Luôn lọc ký tự điều khiển XML 1.0 bất hợp lệ qua hàm `sanitizeXmlText` trước khi đưa vào văn bản.
   - Bảng không viền và bảng Footer bắt buộc đặt tường minh `TableBorders.NONE` để tránh rò viền mặc định trên Word/LibreOffice.
   - Bảo vệ đầy đủ JSONB/trường trống (`Array.isArray`, optional chaining), khóa double-click và dùng guard hủy khi người dùng đổi bản ghi giữa chừng.

3. **Chuẩn đa Lab (SaaS) & Phân quyền:**
   - Không gán cứng tên bệnh viện, tên khoa, địa danh hay họ tên người ký vào mã nguồn  lấy động từ `auth.me.tenant` và hộp thoại cấu hình biểu mẫu (lưu `localStorage` theo `tenant_id`, nút bánh răng cấu hình chỉ hiện cho `canApprove`).
   - Khóa tài chính 2 lớp (`VIEW_INVENTORY_FINANCIAL`): mọi biểu mẫu có cột/trường **Đơn giá, Thành tiền** phải tự động để trống phần tiền nếu tài khoản không có quyền tài chính (kể cả `VIEWER`).

4. **Kiểm chứng bắt buộc:**
   - Chạy `npx tsc --noEmit && npm run build` xác nhận 0 lỗi và `docx` nằm ở chunk lazy-loaded riêng.
   - Chạy Playwright tải tệp `.docx` thực tế, giải nén kiểm tra `word/document.xml`, `word/header*.xml`, `word/footer*.xml` hợp lệ (`VALID_XML`) và chứa đủ cột/mục chuẩn.
