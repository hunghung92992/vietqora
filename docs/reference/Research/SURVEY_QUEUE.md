# SURVEY QUEUE — Hàng đợi Khảo sát Tự động và Điểm lưu Checkpoint

Tài liệu này quản lý hàng đợi ưu tiên cho **Orchestration Engine** và **Coverage Engine** theo `MASTER_PROMPT.md` `v2.0` (Mục 3.1, 3.10, 3.11, 9.1).

> **Trạng thái hàng đợi (`2026-11-27` — `FINAL MASTER SURVEY: CLOSED` tại `RL-024`):** Chiến dịch khảo sát website XN360 ở chế độ `VISUAL READ_ONLY` chính thức **HOÀN TẤT & ĐÓNG (`CLOSED`)**. Đã khảo sát toàn diện trên `10/10` phân hệ, `7` tuyến SSR cấp 1 + `3` lớp tuyến SSR con & Responsive 3 breakpoint (`39/48` `SCR` `81.3%`, `48/53` `UI` `90.6%`, `49/72` `FEAT` `OBSERVED` `68.1%`, `0` `VERIFIED`, `21` `ACCESS_RESTRICTED`, `2` `UNKNOWN`; khép `Q-020`). Giữ nguyên cổng **`Q-014`/`Q-016`**, bảo toàn 100% `Hồ sơ 1 · mục 1`, **KHÔNG tự chạy thêm chiến dịch khảo sát mới**.

---

## 1. Quy ước Trạng thái Hàng đợi

| Trạng thái | Ý nghĩa |
| --- | --- |
| `PENDING` | Đã phát hiện và xếp hàng, chờ khảo sát ở lô tiếp theo. |
| `IN_PROGRESS` | Đang được khảo sát trong phiên hiện tại. |
| `COMPLETED` | Đã hoàn tất khảo sát đầy đủ theo phạm vi `READ_ONLY` (và đã cập nhật tài liệu + `EV-XXX`). |
| `BLOCKED` | Tạm dừng do rào cản kết nối, xác thực (`CAPTCHA`/`2FA`/đăng nhập), `401`/`403`/`429`/`5xx`, PII hoặc cần phê duyệt nhóm B/C/D. |
| `SKIPPED` | Bỏ qua có chủ đích do thuộc `OUT_OF_SCOPE` hoặc trùng route đã khảo sát. |

---

## 2. Hàng đợi Khảo sát hiện tại (`AUTO-XXX`)

| Mã tác vụ (`AUTO-XXX`) | Vòng khảo sát | Nhóm thao tác | Đối tượng (`MOD`/`SCR`/Khu vực) | Mức ưu tiên | Trạng thái | Điều kiện tiên quyết / Rào cản | Phiên (`RL-XXX`) | Ghi chú |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `AUTO-001` | Vòng 1 | `A - READ_ONLY` *(trực quan, không JS)* | Kiểm tra kết nối trình duyệt & trang đăng nhập / trang chủ `https://xn360.cloud/` (`MOD-001`, `SCR-001`) | `P0` | `COMPLETED` | Đã thỏa mãn qua `/browser` (`browser` subagent) ở chế độ chỉ đọc không JS; tab `#trangchu` đã đăng nhập sẵn (`EV-001`) | `RL-011` → `RL-012` | Đã phát hiện 10 phân hệ `MOD-001`–`MOD-010` và 7 thẻ chức năng; không lưu ảnh thô có email tài khoản vào kho; không bấm `Đăng xuất` nên `SCR-002` giữ `NOT_STARTED`/`UNKNOWN` |
| `AUTO-002` | Vòng 1 *(Function-Level Deep Survey)* | `A - READ_ONLY` *(trực quan, không JS)* | Hoàn tất toàn bộ tầng đọc an toàn trên `10/10` phân hệ & `10` lớp tuyến SSR (`39/48` `SCR`, `48/53` `UI`, `49/72` `FEAT` `OBSERVED`). Phần còn lại (`21` `AR`, `2` `UNK`) đã phân loại tường minh | `P0` | `CLOSED` *(PARTIAL — Đóng chiến dịch `FINAL MASTER SURVEY`)* | Giữ nguyên cổng `Q-014`/`Q-016` & A.12 (`0` thao tác ghi, `0` mở thêm SOP mới) | `RL-013` → `RL-024` | `0/10` `COMPLETE` (`10/10` `PARTIAL`); khép `Q-020`, bổ sung `SCR-046`–`048`, `UI-053`, `FEAT-071`–`072` |
| `AUTO-003` | Vòng 2 | `A - READ_ONLY` *(trực quan, không JS)* | Khảo sát UI/UX (`UI-001`–`053`), ma trận trạng thái (`04_UI_UX/UI_COMPONENT_AND_STATE_CATALOG.md`) & kiểm tra Responsive 3 breakpoint Desktop / Tablet `768×1024` / Mobile `390×844` | `P1` | `COMPLETED` *(đã đóng ở `RL-024`)* | Đã đo cục bộ & khôi phục sạch Desktop gốc (`0` request ghi) | `RL-013` → `RL-024` | Xác nhận `UI-053` Bottom Bar (không hamburger), cuộn ngang biểu đồ/bảng `#qc` Mobile |
| `AUTO-004` | Vòng 3 | `A - READ_ONLY` *(tài liệu phân tích)* | Phân tích Chức năng (`FEAT-001`–`072`), Workflow (`WF-001`–`010`), Business Rules (`BR-001`–`018`), Thuật toán (`ALG-001`–`006`), `CALC-001`–`022`, `ENT-001`–`014`, `TC-001`–`064` & Kế hoạch tái xây dựng | `P1` | `COMPLETED` *(đã đóng ở `RL-024`)* | Tách bạch `AS-IS`/`TO-BE`; phần nội bộ server & Mục 2–8 CLSI giữ `INFERRED`/`UNKNOWN` | `RL-013` → `RL-024` | Không suy diễn logic server thành `VERIFIED`; giữ cổng `Q-016` trong `REBUILD_PLAN.md` |
| `AUTO-005` | Vòng 4 *(tùy chọn)* | `B / C / D` | Kiểm thử tương tác có kiểm soát (không thực hiện trong chiến dịch `VISUAL READ_ONLY`) | `P2` | `CLOSED / NOT_EXECUTED` | Khóa mặc định trên Production (`Q-014`/`Q-015`/`Q-016`, `BACKUP_RESTORE_ASSESSMENT.md` `NOT READY`) | Không chạy | `0` thao tác B/C/D; bảo toàn tuyệt đối Production |

---

## 3. Checkpoint Đóng Chiến dịch (Final Closeout Pointer — `CLOSED`)

- **Trạng thái chiến dịch khảo sát XN360:** **`CLOSED` (`FINAL MASTER SURVEY COMPLETED — 2026-11-27`)**.
- **Tổng kết cuối cùng (`RL-024 FINAL CLOSEOUT`):** Đã hoàn tất 100% phạm vi `VISUAL READ_ONLY` an toàn trên `10/10` phân hệ, `7` tuyến SSR cấp 1 + `3` lớp tuyến SSR con (`SCR-046`–`048`) và Responsive 3 breakpoint (`UI-053`, `FEAT-072`): **`39/48` `SCR` (`81.3%`)**, **`48/53` `UI` (`90.6%`)**, **`49/72` `FEAT` `OBSERVED` (`68.1%`)**, **`0` `VERIFIED`**, **`21` `ACCESS_RESTRICTED` (`29.2%`)**, **`2` `UNKNOWN` (`2.8%`)**; `0/10` `COMPLETE` (`10/10` `PARTIAL`).
- **Tình trạng bàn giao cuối:** Tab Chrome đã trả về Desktop gốc tại `https://xn360.cloud/#trangchu`, bảo toàn 100% tài khoản `[REDACTED]` & thanh `Tiếp tục làm việc: Hồ sơ 1 · mục 1`; giữ nguyên cổng `Q-014`/`Q-016`, `0` tệp mới tạo (`56` `.md`), `0` mã nguồn (`app/` không tồn tại), `0` ghi Production, `11/11` tệp `11_Evidence/EV-001`–`EV-011` nguyên vẹn Append-Only.
- **Chính sách sau đóng chiến dịch:** **KHÔNG** tự động khởi chạy vòng khảo sát mới (`RL-025+`). Mọi bước tiếp theo (nếu có) thuộc pha thiết kế/kiến trúc Clean-Room `TO-BE` hoặc chỉ khi người dùng ban hành chỉ thị mới rõ ràng.
