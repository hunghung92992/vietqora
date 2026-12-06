# Hướng dẫn dự án VIETQORA (cho Codex)

1. BẮT BUỘC đọc và tuân thủ nghiêm ngặt toàn bộ nội dung tệp `CLAUDE.md` ở thư mục gốc trước khi sửa bất kỳ mã nguồn nào (đặc biệt Mục 2.5 về giao diện tối giản 3 lớp cho `LAB_STAFF`, `VIEWER`, `LAB_ADMIN`).
2. Môi trường thực thi của máy phát triển:
   - Frontend (`web/`): chạy lệnh `npm`, `npx`, Playwright trực tiếp trên Windows PowerShell.
   - Backend Rust (`crates/`) & Supabase: chạy qua WSL2 bằng cú pháp `wsl -e bash -lc "cd /mnt/e/HUNG/Newapp/vietqora && <lệnh>"`.
3. KHÔNG tự ý chạy `git commit` hoặc `git push` trừ khi người dùng yêu cầu rõ ràng.
4. Phân công subagent tự động để tối ưu tốc độ và hạn mức:
   - Giao toàn bộ việc đọc mã nguồn diện rộng, soi XML trong `docs/templates/` và quét log cho subagent `explorer`.
   - Sau khi viết code và build xanh, gọi subagent `reviewer` để kiểm toán độc lập và vá sạch lỗi High/Medium trước khi báo cáo.

- Luôn tuân thủ mục **Quy ước Giao ca Tự động (AGY ⇄ Codex)** trong `CLAUDE.md` (đọc `HANDOFF.md` đầu phiên và cập nhật cuối phiên).
