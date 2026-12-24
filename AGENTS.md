# Hướng dẫn dự án VIETQORA (cho AGY & Codex)

1. BẮT BUỘC đọc và tuân thủ nghiêm ngặt toàn bộ nội dung tệp `CLAUDE.md` ở thư mục gốc trước khi sửa bất kỳ mã nguồn nào (đặc biệt Mục 2.5 về giao diện tối giản 3 lớp cho `LAB_STAFF`, `VIEWER`, `LAB_ADMIN`).
2. **Kỷ luật kiểm thử bắt buộc:** **Sau mỗi lần sửa, chạy `fmt`, `clippy`, `nextest` (kèm `cargo test --doc` cho doctest). Không xóa hoặc nới lỏng test để cho qua; test lỗi thì báo nguyên nhân trước.**
   - Sử dụng `cargo llvm-cov` để soi phần chưa được test, `cargo audit` và `cargo deny check` để kiểm tra lỗ hổng & giấy phép thư viện.
   - Lưu file test Playwright E2E trực tiếp vào repo để chạy lại không tốn token; dùng Chrome DevTools kiểm tra UI/a11y; test tải bằng `oha` và `k6` **chỉ chạy trên local/staging với dữ liệu giả, tuyệt đối không chạy trên bản thật**.
3. Môi trường thực thi của máy phát triển:
   - Frontend (`web/`): chạy lệnh `npm`, `npx`, Playwright trực tiếp trên Windows PowerShell.
   - Backend Rust (`crates/`) & Supabase: chạy qua WSL2 bằng cú pháp `wsl -e bash -lc "cd /mnt/e/HUNG/Newapp/vietqora && <lệnh>"`.
4. KHÔNG tự ý chạy `git commit` hoặc `git push` trừ khi người dùng yêu cầu rõ ràng.
5. Phân công subagent tự động để tối ưu tốc độ và hạn mức:
   - Giao toàn bộ việc đọc mã nguồn diện rộng, soi XML trong `docs/templates/` và quét log cho subagent `explorer`.
   - Sau khi viết code và build xanh, gọi subagent `reviewer` để kiểm toán độc lập và vá sạch lỗi High/Medium trước khi báo cáo.

- Luôn tuân thủ mục **Quy ước Giao ca Tự động (AGY ⇄ Codex)** trong `CLAUDE.md` (đọc `HANDOFF.md` đầu phiên và cập nhật cuối phiên).
