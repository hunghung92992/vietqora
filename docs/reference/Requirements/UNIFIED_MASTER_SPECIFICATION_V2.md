# UNIFIED MASTER SPECIFICATION v2.0 — Đặc tả Tổng thể Hợp nhất Đầy đủ 3 Phiên bản (`XN360` + `QC Lab Manager Pro` + `WEB SPECIFICATION v1.1`)

- **Phiên bản / Phiên tạo:** **`v2.0 (All-in-One Unified Release)`** (`2026-11-27` — **`RL-026`**, `TO-BE UNIFIED MASTER SPECIFICATION`)
- **Chính sách áp dụng:** **`ZERO-CODE / DOCUMENTATION-FIRST`**, **`CLEAN-ROOM INDEPENDENT RECONSTRUCTION`** (`0` tệp mã nguồn ứng dụng, chưa tạo `app/`, bảo toàn 100% tách bạch hồ sơ khảo sát `AS-IS` của XN360 tại `01_Research/` & `11_Evidence/EV-001`–`EV-011`, chiến dịch khảo sát website XN360 vẫn giữ trạng thái **`CLOSED`**).
- **Ba nguồn phiên bản được hợp nhất đầy đủ (không bỏ sót bất kỳ tính năng nào):**
  1. **Phiên bản 1 — `XN360` (`AS-IS` đã khảo sát `RL-001`–`RL-024`, `CLOSED`):** 10 phân hệ web & tri thức xét nghiệm (`MOD-001`–`MOD-010`), 5 bước IQC `CLSI C24`, 8 chuẩn Xác nhận phương pháp CLSI/ISO (`CALC-001`–`022`), ISO 15189/QĐ 2429 (`PL-03`, `PL-06`), Tiêu bản `CC BY 4.0`, Thư viện XN, Mô phỏng 3D, Văn bản, Tin tức, Bài viết.
  2. **Phiên bản 2 — `QC Lab Manager Pro` (`RL-025`, `tai-lieu-ky-thuat-toan-dien-qclab-manager.docx`):** Nâng cấp IQC (`Closed/Open Expiry` 3 màu, Lập lịch & **Hard-Lock**, `7T`, Across-Level `R_4s`/`2_2s`, Sigma Dynamic Rules, Tabular `CUSUM`, `Youden`, `OPSpecs`, xuất sổ ISO Excel/PDF), Ngoại kiểm EQA `ISO 13528` (`MOD-011`, `CALC-027`–`028`), CAPA 4 bước `5M` + Lock (`MOD-012`), Cầu nối LIS `RS232/TCP` `ASTM`/`HL7` lọc PII + Optional Offline Sync (`MOD-013`), RBAC 5 cấp + `user_menu_settings` + Audit JSON `before_json`/`after_json`.
  3. **Phiên bản 3 — `WEB SPECIFICATION v1.1` (`RL-026`, `E:\HUNG\Dự Án Mới\web-SPEC.rtf`, nhãn nguồn `USER_SPECIFIED`):** Kiến trúc **SaaS Multi-Tenant đa Lab thương mại hóa**, mô hình **3 loại tài khoản** (`ACC-001` Super / `ACC-002` Lab Admin / `ACC-003` Thành viên Lab), **vòng đời phê duyệt Lab** (`LAB-01`–`LAB-05`), luồng đăng nhập & `Lab Switcher`, quy tắc độc lập 3 phân hệ kỹ thuật (`WS-BR-015`–`018`), và **5 phân hệ quản trị & vận hành Lab hoàn chỉnh** (`MOD-014` Thiết bị & Vật tư hóa chất, `MOD-015` Lịch sự kiện & Cảnh báo 6 nguồn, `MOD-016` Báo cáo thống kê tổng hợp, `MOD-017` Quản trị Hệ thống & Đa Lab, `MOD-018` Nhật ký Hệ thống & Kiểm toán).
- **Kiến trúc nền tảng đích (`TO-BE`):** **Web-First SaaS Multi-Tenant (`React + TypeScript + Apache ECharts` / `Python + FastAPI` / `PostgreSQL + SQLAlchemy + RLS` / `NumPy + SciPy`)** + **Local LIS Edge Bridge** (`RS232/COM`, `TCP/IP`, `ASTM`/`HL7`) & **Optional Edge Offline Sync**.

> **Nguyên tắc phân tách bằng chứng (`MASTER_PROMPT.md` Mục 8.2 & `web-SPEC v1.1` Mục 9–10):**
> - Mọi nội dung nguồn từ `web-SPEC.rtf` giữ nguyên nhãn gốc **`[USER_SPECIFIED]`** và được chuyển hóa thành đặc tả thiết kế **`[TO-BE EXTENSION — WEB-SPEC]`**; tuyệt đối **không** gắn nhãn `OBSERVED`/`VERIFIED` cho phần chưa có bằng chứng website thực tế.
> - Bảo toàn 100% hệ mã ID ổn định đã có (`MOD-001`–`013`, `FR-001`–`045`, `NFR-001`–`015`, `CALC-001`–`028`, `API-001`–`035`, `ADR-001`–`013`, `TC-001`–`080`); mọi nội dung hợp nhất mới ở `RL-026` được cấp dãy mã nối tiếp sạch (**`MOD-014`–`018`**, **`FR-046`–`065`**, **`NFR-016`–`020`**, **`API-036`–`050`**, **`ADR-014`–`016`**, **bảng DDL `#32`–`#43`**, **`TC-081`–`096`**).

---

## 1. Ma trận Hợp nhất Toàn diện 3 Phiên bản → `XN360-Rebuild Unified v2.0`

| Miền năng lực | Phiên bản 1: `XN360` (`AS-IS`) | Phiên bản 2: `QC Lab Manager Pro` (`RL-025`) | Phiên bản 3: `WEB SPEC v1.1` (`USER_SPECIFIED`) | **Bản Hợp nhất Đầy đủ `XN360 Unified v2.0` (`TO-BE`)** |
| --- | --- | --- | --- | --- |
| **Mô hình Multi-Tenant & Thương mại hóa** | Tài khoản đơn gói `Miễn phí` (tối đa 3 Lab nội bộ) | Đa phòng/khoa nội bộ, khóa `HWID` Desktop | **SaaS Multi-Tenant đa Lab độc lập**, đăng ký Lab mới, Super phê duyệt (`LAB-01`–`05`), sẵn sàng thương mại hóa | **`saas_tenants` + PostgreSQL RLS + Vòng đời `LAB-01`–`05` + Gói thuê bao SaaS + Signed Edge Token** (`MOD-017`, `ADR-015`, `FR-046`–`048`) |
| **Tài khoản, Đăng nhập & Phân quyền** | 1 loại tài khoản dùng chung Lab (`Q-006`) | **RBAC 5 vai trò** (`SUPERADMIN`, `ADMIN`, `QA`, `TRUONG_KHOA`, `VIEWER`) + `user_menu_settings` | **3 loại tài khoản** (`ACC-001` Super chọn Lab; `ACC-002` Lab Admin 1-1; `ACC-003` Thành viên Lab có bộ quyền riêng), 1 cổng đăng nhập chung | **Mô hình 2 chiều hợp nhất:** 3 tầng tài khoản (`ACC-001`/`002`/`003`) × RBAC 5 vai trò + phân quyền CRUD chi tiết từng thành viên (`iam_member_permissions`) + `user_menu_settings` + `Lab Switcher` cho Super (`ADR-014`, `FR-049`–`051`) |
| **Trang chính & Điều hướng (`MOD-001`)** | Bento 7 thẻ, thanh Tiếp tục làm việc, Video, Liên kết ngoài | Trung tâm cảnh báo 4 nguồn trên Header | Trang tổng quan Lab, thông tin hoạt động, cảnh báo quan trọng, điều hướng theo quyền | **Dashboard Tổng quan Lab theo quyền** + Bento điều hướng động (`user_menu_settings`) + Trung tâm Cảnh báo **6 nguồn** + Thanh Tiếp tục làm việc (`MOD-001`) |
| **Xác nhận Phương pháp (`MOD-002`)** | 8 chuẩn CLSI/ISO (`EP15-A3`, `MU`, `EP06`, `EP28`, `EP17`, `EP12`, `EP09`, `EP26/31`) | `Passing-Bablok`, `Deming` | Phân hệ **Xác nhận** kỹ thuật chuyên sâu, **độc lập cấu trúc**, liên kết chéo với Nội–Ngoại Kiểm & 2429-BYT (`WS-BR-015`–`018`) | Giữ độc lập trọn bộ `MOD-002` (`CALC-009`–`022`) + **Liên kết chéo 2 chiều** kéo dữ liệu thực tế từ `MOD-003`/`011` và đính kèm làm minh chứng `MOD-004` (`ADR-016`, `FR-062`) |
| **Nội kiểm IQC (`MOD-003`) & Ngoại kiểm EQA (`MOD-011`)** | 5 bước IQC `CLSI C24`, 12 quy tắc Westgard, SDI, Sigma; chưa có EQA | IQC nâng cao (`Expiry 3 màu`, `Hard-Lock`, `7T`, Across-Level, Sigma Dynamic, `CUSUM`, `Youden`, `OPSpecs`, Excel/PDF) + **EQA `ISO 13528`** (`Z`, `%Bias`, `En`) | Nhóm nghiệp vụ **Nội – Ngoại Kiểm** quản lý IQC & EQA, độc lập với Xác nhận & 2429-BYT | Nhóm điều hướng **"Nội – Ngoại Kiểm"** gồm 2 phân hệ chặt chẽ **`MOD-003` (IQC)** & **`MOD-011` (EQA)** đầy đủ `CALC-001`–`008` + `CALC-023`–`028`, liên kết chéo sang `MOD-002`, `MOD-004`, `MOD-012`, `MOD-014`, `MOD-015` |
| **2429-BYT, ISO 15189 & Quy trình (`MOD-004`)** | 190 TL ISO 15189, `PL-03` (108 BM), `PL-06` (169 tiêu chí 2429) chỉ xem | Không có | 2 mục **2429-BYT** (theo dõi thực hiện, biểu mẫu, đánh giá, báo cáo) & **Quy trình** (chuyên môn + hệ thống) | Hợp nhất **`MOD-004`**: Kho chuẩn ISO 15189/31 QT/108 BM + **Công cụ Tự đánh giá & Theo dõi thực hiện QĐ 2429-BYT theo từng Lab** (`qms_2429_assessments`) + Quản lý phiên bản SOP nội bộ Lab + Liên kết tạo CAPA (`FR-061`–`062`) |
| **Thiết bị & Vật tư hóa chất (`MOD-014` MỚI)** | Chỉ có bảng danh mục `Thiết bị` phẳng trong Bước 1 IQC | Quản lý lô QC (`Closed/Open Expiry`), nhắc lịch bảo trì | Phân hệ chuyên biệt **Thiết bị & vật tư hóa chất** (danh mục, thông tin, vật tư, hóa chất, tình trạng, sử dụng, cảnh báo) | **`MOD-014` (`[TO-BE EXTENSION — WEB-SPEC]`):** Lý lịch thiết bị, nhật ký hiệu chuẩn/bảo trì, danh mục & tồn kho hóa chất/vật tư theo lô (`Closed/Open Expiry`, ngưỡng tồn tối thiểu), liên kết thẳng `MOD-003`, `MOD-013`, `MOD-015` (`FR-052`–`055`) |
| **Lịch sự kiện & Cảnh báo (`MOD-015` MỚI)** | Không có | `AlertService` 4 nguồn + Lịch chạy IQC | Phân hệ **Lịch sự kiện và cảnh báo** (lịch sự kiện, thời hạn, cảnh báo công việc, hiển thị lịch theo thời gian) | **`MOD-015` (`[TO-BE EXTENSION — WEB-SPEC]`):** Calendar View tổng hợp (Ngày/Tuần/Tháng) hợp nhất lịch IQC, hạn EQA, lịch bảo trì/hiệu chuẩn thiết bị, hạn CAPA, kỳ rà soát 2429/SOP, sự kiện Lab + **Trung tâm Cảnh báo 6 nguồn** (`FR-056`–`057`) |
| **Báo cáo Thống kê (`MOD-016` MỚI)** | Xuất Excel Bước 5 IQC | Xuất sổ L-J Excel & PDF | Phân hệ **Báo cáo thống kê** (nghiệp vụ, theo thời gian, theo danh mục, thống kê hoạt động, xuất báo cáo) | **`MOD-016` (`[TO-BE EXTENSION — WEB-SPEC]`):** Trung tâm BI & Báo cáo Tổng hợp đa phân hệ (IQC/Sigma, EQA, MV, 2429-BYT, CAPA, Thiết bị/Hóa chất) theo thời gian/khoa/danh mục, biểu đồ `Apache ECharts`, lưu mẫu & xuất `Excel`/`PDF` (`FR-058`–`059`) |
| **Quản lý CAPA (`MOD-012`)** | Ô ghi chú ngắn ở Bước 4 `#qc` | CAPA 4 bước `ISO 15189`, rủi ro 4 cấp, `5M`, Lock CAPA | Phân hệ **Quản lý CAPA** đủ 7 bước (ghi nhận, phân loại, RCA, đề xuất, theo dõi, hiệu lực, đóng) | **`MOD-012`** đáp ứng trọn vẹn cả 4 pha QCLab & 7 bước `web-SPEC`, nhận sự cố từ 5 nguồn (`IQC`, `EQA`, `AUDIT_2429`, `EQUIPMENT`, `MANUAL`) & khóa bất biến `LOCKED` (`FR-035`–`037`) |
| **LIS Edge Bridge & Edge Sync (`MOD-013`)** | Không có | `RS232/TCP`, hộp đen `ASTM`/`HL7`, `device_test_maps`, Offline Sync Push/Pull + Ghost Cleaning | Hỗ trợ kiến trúc mở rộng đa Lab | **`MOD-013`**: **Local LIS Edge Bridge** đa thiết bị theo `tenant_id` (xác thực `Signed Edge Device Token`), lọc sạch PII bệnh nhân + **Optional Edge Offline Sync** (`FR-039`–`042`, `FR-045`) |
| **Thư viện, Văn bản, Tin tức & Tri thức (`MOD-005`–`010`)** | Tiêu bản (`MOD-005`), Thư viện XN (`MOD-006`), 3D (`MOD-007`), Văn bản (`MOD-008`), Tin tức (`MOD-009`), Bài viết (`MOD-010`) | Không có | Thư viện dùng chung, Văn bản hành chính, Tin tức | Giữ trọn bộ **`MOD-005`–`010`** dùng chung toàn nền tảng (do `Super` quản trị) + **mở rộng không gian tài liệu/văn bản hành chính & thông báo nội bộ riêng theo từng Lab** (`FR-060`) |
| **Quản trị Hệ thống & Đa Lab (`MOD-017` MỚI)** | Chỉ có Đổi MK / Góp ý | Quản lý tài khoản & menu trong 1 cơ sở | Phân hệ **Quản trị** (thông tin Lab, tài khoản, thành viên, phân quyền, cấu hình) tùy theo loại tài khoản | **`MOD-017` (`[TO-BE EXTENSION — WEB-SPEC]`):** Cổng Super (duyệt/từ chối/tạm ngưng Lab `LAB-01`–`05`, danh sách toàn hệ thống, `Lab Switcher`, gói thuê bao) + Cổng Lab Admin (thông tin Lab, cấu hình riêng, tạo thành viên `ACC-003`, gán vai trò & quyền CRUD chi tiết) (`FR-046`–`051`) |
| **Nhật ký Hệ thống (`MOD-018` MỚI)** | Không có UI tra cứu | Bảng `audit_events` JSON `old/new` + IP | Phân hệ **Nhật ký hệ thống** (đăng nhập/xuất, thao tác, thay đổi dữ liệu, cấu hình, quyền hạn, sự kiện quản trị) | **`MOD-018` (`[TO-BE EXTENSION — WEB-SPEC]`):** Giao diện tra cứu/lọc/xuất Nhật ký Hệ thống & Kiểm toán (`audit_events` + `sys_auth_sessions_log`), tách phạm vi xem theo Lab (Lab Admin) và toàn hệ thống (Super, đánh dấu rõ mọi phiên Super can thiệp Lab) (`FR-063`–`065`) |

---

## 2. Kiến trúc Tài khoản Multi-Tenant 3 Tầng, Phân quyền Hợp nhất & Vòng đời Lab (`[USER_SPECIFIED → TO-BE]`)

### 2.1. Hợp nhất 03 Loại Tài khoản (`web-SPEC v1.1`) × RBAC 5 Vai trò (`QC Lab Manager Pro`)

| Mã Tài khoản | Loại Tài khoản (`web-SPEC`) | Vai trò RBAC mặc định (`QCLab`) | Phạm vi Lab (`tenant_id`) | Quyền & Quy tắc Cốt lõi |
| --- | --- | --- | --- | --- |
| **`ACC-001`** | **Super** *(Quản trị toàn hệ thống)* | `SUPERADMIN` | **Toàn bộ hệ thống** (không gắn cứng 1 Lab; chọn Lab qua `Lab Switcher`) | Quản lý danh sách tất cả Lab; phê duyệt/từ chối/tạm ngưng Lab (`LAB-01`–`05`); can thiệp quản trị bất kỳ Lab nào (mọi thao tác ghi dấu `actor_is_super = true` + `impersonated_tenant_id`); quản lý kho tri thức dùng chung (`MOD-005`–`010`) & cấu hình thương mại hóa. |
| **`ACC-002`** | **Lab** *(Tài khoản quản trị Lab)* | `ADMIN` *(đồng thời là thành viên chính của Lab đó)* | **Chính xác `1` Lab được sở hữu** (`1-to-1`, `WS-BR-003`) | Đăng ký tạo Lab mới (chờ Super duyệt); quản trị thông tin & cấu hình riêng của Lab; tạo/vô hiệu hóa tài khoản thành viên (`ACC-003`); thiết lập vai trò & **quyền CRUD chi tiết + ẩn/hiện menu** cho từng thành viên; không được truy cập Lab khác. |
| **`ACC-003`** | **Thành viên Lab** *(Người sử dụng trong Lab)* | Gán 1 vai trò gốc (`TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`) + **Bộ quyền CRUD cá nhân** (`iam_member_permissions`) | **Chính xác `1` Lab được phân công** (`WS-BR-007`) | Do `ACC-002` tạo; không thể tự chuyển sang Lab khác; chỉ nhìn thấy menu và thực hiện đúng thao tác CRUD/duyệt theo bộ quyền cá nhân; tài khoản `VIEWER` bị khóa chỉ đọc 2 lớp (UI + API `403`). |

### 2.2. Vòng đời Trạng thái Đăng ký Lab (`LAB-01`–`LAB-05`) & Luồng Đăng nhập Chung

```mermaid
stateDiagram-v2
    [*] --> LAB_01_Pending: ACC-002 Đăng ký Lab mới (API-036)
    LAB_01_Pending --> LAB_02_Approved: ACC-001 Super Phê duyệt (API-037)
    LAB_01_Pending --> LAB_03_Rejected: ACC-001 Super Từ chối (ghi lý do)
    LAB_02_Approved --> LAB_04_Active: Khởi tạo schema/seed mặc định & kích hoạt
    LAB_04_Active --> LAB_05_Suspended: ACC-001 Super Tạm ngưng (vi phạm / hết hạn gói)
    LAB_05_Suspended --> LAB_04_Active: ACC-001 Super Mở lại hoạt động
```

**Quy trình điều hướng sau Cổng Đăng nhập Chung (`Unified Login Portal`):**
1. **`ACC-001` (Super):** Xác thực thành công → Điều hướng vào **Màn hình Quản trị Toàn hệ thống / Chọn Lab (`Lab Switcher`)** → Super chọn bất kỳ Lab nào để vào giao diện vận hành Lab đó và có thể chuyển đổi Lab bất kỳ lúc nào (ghi `sys_auth_sessions_log` + `iam_super_lab_sessions`).
2. **`ACC-002` (Lab Admin):** Xác thực thành công → Hệ thống tự xác định Lab duy nhất gắn với tài khoản → Kiểm tra trạng thái Lab:
   - `LAB-04 (Active)` → Chuyển thẳng tới **Trang chính (`MOD-001`) của Lab**, không hỏi chọn Lab.
   - `LAB-01 (Pending)` / `LAB-03 (Rejected)` / `LAB-05 (Suspended)` → Hiển thị màn hình trạng thái Lab (kèm lý do/hướng dẫn liên hệ quản trị), chặn truy cập các phân hệ nghiệp vụ (`403 LAB_NOT_ACTIVE`).
3. **`ACC-003` (Thành viên Lab):** Xác thực thành công → Hệ thống tự xác định Lab được phân công → Kiểm tra đồng thời `Lab = LAB-04 (Active)` và `user.is_active = true` → Chuyển thẳng tới **Trang chính (`MOD-001`) của Lab**, chỉ render menu/chức năng theo `iam_user_menu_settings` + `iam_member_permissions`, cấm tuyệt đối chuyển sang Lab khác.

---

## 3. Bản đồ 18 Phân hệ Thống nhất (`MOD-001`–`MOD-018`) & Quy tắc Liên kết Chéo Độc lập

### 3.1. Danh mục Đầy đủ 18 Phân hệ (`100%` tính năng 3 phiên bản)

| Mã (`MOD`) | Nhóm điều hướng UI | Tên phân hệ Thống nhất (`TO-BE v2.0`) | Nguồn hợp nhất | Phân loại nguồn |
| --- | --- | --- | --- | --- |
| `MOD-001` | Tổng quan | **Trang chính & Dashboard Lab** | XN360 + QCLab + `web-SPEC #01` | `AS-IS` + `[TO-BE EXTENSION]` |
| `MOD-002` | Quản lý Chất lượng | **Xác nhận Phương pháp (8 chuẩn CLSI/ISO)** *(độc lập theo `WS-BR-018`)* | XN360 + QCLab + `web-SPEC #04` | `AS-IS` + `[TO-BE EXTENSION]` |
| `MOD-003` | Nội – Ngoại Kiểm | **Nội kiểm IQC Nâng cao (`CLSI C24` + Westgard/CUSUM/Youden/OPSpecs/Hard-Lock)** | XN360 + QCLab + `web-SPEC #03` | `AS-IS` + `[TO-BE EXTENSION]` |
| `MOD-011` | Nội – Ngoại Kiểm | **Ngoại kiểm EQA (`ISO 13528`: `Z-score`, `%Bias`, `En`)** | QCLab + `web-SPEC #03` | `[TO-BE EXTENSION — QCLAB]` |
| `MOD-004` | Quản lý Chất lượng | **2429-BYT, ISO 15189 & Quản lý Quy trình (SOP)** *(độc lập theo `WS-BR-018`)* | XN360 + `web-SPEC #02 & #10` | `AS-IS` + `[TO-BE EXTENSION]` |
| `MOD-012` | Quản lý Chất lượng | **Quản lý Sự cố & CAPA (`ISO 15189` 4 pha / 7 bước + `5M` + Lock)** | QCLab + `web-SPEC #08` | `[TO-BE EXTENSION — QCLAB & WEB-SPEC]` |
| `MOD-014` | Vận hành Lab | **Quản lý Thiết bị, Vật tư & Hóa chất** | `web-SPEC #05` + QCLab Expiry | `[TO-BE EXTENSION — WEB-SPEC]` |
| `MOD-015` | Vận hành Lab | **Lịch Sự kiện & Trung tâm Cảnh báo (6 nguồn)** | `web-SPEC #06` + QCLab Alerts | `[TO-BE EXTENSION — WEB-SPEC]` |
| `MOD-016` | Vận hành Lab | **Báo cáo & Thống kê Tổng hợp (BI Multi-Module)** | `web-SPEC #07` + QCLab Reports | `[TO-BE EXTENSION — WEB-SPEC]` |
| `MOD-013` | Tích hợp & Kỹ thuật | **Cầu nối LIS Cục bộ (`RS232/TCP ASTM/HL7`) & Optional Edge Offline Sync** | QCLab (`RL-025`) | `[TO-BE EXTENSION — QCLAB]` |
| `MOD-005` | Thư viện & Tri thức | **Tiêu bản Hình thái (`CC BY 4.0` + Luyện đọc)** | XN360 + `web-SPEC #09` | `AS-IS` + Clean-Room |
| `MOD-006` | Thư viện & Tri thức | **Thư viện Xét nghiệm Lâm sàng** | XN360 + `web-SPEC #09` | `AS-IS` + Clean-Room |
| `MOD-007` | Thư viện & Tri thức | **Mô phỏng 3D Nguyên lý Xét nghiệm** | XN360 + `web-SPEC #09` | `AS-IS` + Clean-Room *(Pha sau)* |
| `MOD-008` | Thư viện & Tri thức | **Văn bản Pháp quy & Hành chính nội bộ Lab** | XN360 + `web-SPEC #11` | `AS-IS` + `[TO-BE EXTENSION]` |
| `MOD-009` | Thư viện & Tri thức | **Tin tức, Sự kiện & Thông báo nội bộ Lab** | XN360 + `web-SPEC #12` | `AS-IS` + `[TO-BE EXTENSION]` |
| `MOD-010` | Thư viện & Tri thức | **Bài viết Chuyên môn & Tài liệu Dùng chung** | XN360 + `web-SPEC #09` | `AS-IS` + Clean-Room |
| `MOD-017` | Quản trị Hệ thống | **Quản trị Hệ thống, Multi-Tenant Đa Lab & Phân quyền** | `web-SPEC #13` + QCLab RBAC | `[TO-BE EXTENSION — WEB-SPEC]` |
| `MOD-018` | Quản trị Hệ thống | **Nhật ký Hệ thống & Kiểm toán (`System Audit Trail UI`)** | `web-SPEC #14` + QCLab Audit | `[TO-BE EXTENSION — WEB-SPEC]` |

### 3.2. Sơ đồ Liên kết Chéo Nghiệp vụ (Bảo toàn Độc lập Cấu trúc `WS-BR-015`–`018`)

```mermaid
flowchart LR
    M02["MOD-002: Xác nhận PP\n(8 chuẩn CLSI/ISO — Độc lập)"]
    M03["MOD-003: Nội kiểm IQC\n(CLSI C24 + Westgard/CUSUM/Hard-Lock)"]
    M11["MOD-011: Ngoại kiểm EQA\n(ISO 13528: Z-score/Bias/En)"]
    M04["MOD-004: 2429-BYT & ISO 15189\n(169 tiêu chí + 31 QT — Độc lập)"]
    M12["MOD-012: Quản lý CAPA\n(5M RCA + Lock CAPA)"]
    M14["MOD-014: Thiết bị & Vật tư/Hóa chất"]
    M13["MOD-013: LIS Edge Bridge & Sync"]
    M15["MOD-015: Lịch & Cảnh báo 6 nguồn"]
    M16["MOD-016: Báo cáo Thống kê BI"]

    M13 -->|"ASTM/HL7 tự tạo lượt QC"| M03
    M14 -->|"Thiết bị, lô hóa chất/QC, HSD"| M03
    M14 -->|"Lịch hiệu chuẩn/bảo trì"| M15
    M03 <-->|"Kéo dữ liệu độ lặp/MU/đối chiếu (không gộp bảng)"| M02
    M11 <-->|"Bias/độ đúng ngoại kiểm"| M02
    M03 -->|"Vi phạm REJECTION"| M12
    M11 -->|"|Z|>=3 hoặc |En|>1"| M12
    M04 -->|"Tiêu chí không đạt"| M12
    M14 -->|"Sự cố hỏng thiết bị"| M12
    M02 -->|"Minh chứng tiêu chí 2429"| M04
    M03 -->|"Minh chứng nội kiểm 2429"| M04
    M11 -->|"Minh chứng ngoại kiểm 2429"| M04
    M12 -->|"Hồ sơ CAPA đã khóa"| M04
    M03 --> M15
    M11 --> M15
    M12 --> M15
    M04 --> M15
    M02 --> M16
    M03 --> M16
    M11 --> M16
    M04 --> M16
    M12 --> M16
    M14 --> M16
```

---

## 4. Danh mục Yêu cầu Chức năng Mới Bổ sung (`FR-046`–`FR-065` — `[TO-BE EXTENSION — WEB-SPEC]`)

*(Nối tiếp `FR-001`–`025` của XN360 MVP 1–2 và `FR-026`–`045` của `QC Lab Manager Pro` → Tổng toàn hệ thống **`65` FR**.)*

### 4.1. Quản trị Multi-Tenant, Tài khoản 3 Tầng & Phân quyền (`MOD-017` — `FR-046`–`FR-051`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-046` | `MOD-017` | **Đăng ký Tạo Lab Mới (`ACC-002` Self-Onboarding):** Cho phép đơn vị xét nghiệm đăng ký Lab mới kèm thông tin cơ sở, mã Lab đề xuất và tài khoản quản trị Lab (`ACC-002`); hồ sơ khởi tạo ở trạng thái **`LAB-01 (Pending)`**. | Không cho đăng nhập vào phân hệ nghiệp vụ khi Lab còn ở `LAB-01`; đảm bảo ràng buộc `1` tài khoản `ACC-002` chỉ sở hữu `1` Lab (`WS-BR-003`). | `API-036`, `TC-081` |
| `FR-047` | `MOD-017` | **Quy trình Super Phê duyệt / Từ chối / Tạm ngưng Lab (`LAB-01`–`LAB-05`):** Cho phép `ACC-001` (Super) xem danh sách toàn bộ Lab, lọc theo trạng thái, thực hiện `Approve` (`LAB-02 → LAB-04`), `Reject` (`LAB-03`, bắt buộc nhập lý do), `Suspend` (`LAB-05`) hoặc `Reactivate` (`LAB-04`). | Mọi chuyển trạng thái Lab phải được ghi vào `audit_events` kèm người duyệt & lý do; khi chuyển sang `LAB-05`, mọi phiên hoạt động của `ACC-002`/`ACC-003` thuộc Lab đó bị chặn tức thời (`403`). | `API-037`, `TC-082` |
| `FR-048` | `MOD-017` | **Cách ly Dữ liệu Multi-Tenant Tuyệt đối & Cấu hình Riêng theo Lab:** Mọi bảng dữ liệu nghiệp vụ bắt buộc gắn `tenant_id` kết hợp **PostgreSQL Row-Level Security (RLS)**; mỗi Lab có cấu hình riêng (`config_json`: tham số cảnh báo, đơn vị mặc định, quy tắc Westgard, gói thương mại hóa). | Mọi truy vấn API có `tenant_id` khác với token của `ACC-002`/`ACC-003` đều trả `403`/`404` và `0` bản ghi rò rỉ chéo Lab (`TC-083`); thay đổi cấu hình Lab A không ảnh hưởng Lab B. | `API-039`, `ADR-015`, `TC-083` |
| `FR-049` | `MOD-017` | **Cổng Đăng nhập Chung & Điều hướng Thông minh theo Loại Tài khoản:** 1 trang đăng nhập duy nhất tự nhận diện `ACC-001` (Super → màn hình chọn Lab `Lab Switcher`), `ACC-002` (Lab Admin → vào thẳng Lab mình nếu `LAB-04`), `ACC-003` (Thành viên → vào thẳng Lab được phân công theo quyền cá nhân). | `ACC-002`/`ACC-003` không hiển thị `Lab Switcher` và không thể đổi `tenant_id` qua tham số URL/header; `ACC-001` chuyển Lab mượt mà với biểu ngữ hiển thị rõ tên Lab đang làm việc. | `API-001`, `API-038`, `TC-084` |
| `FR-050` | `MOD-017` | **Quản lý Thành viên Lab (`ACC-003`) & Phân quyền CRUD Chi tiết từng Cá nhân:** `ACC-002` tạo, sửa, khóa/mở tài khoản thành viên trong Lab của mình; gán vai trò gốc (`TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`) và tùy biến ma trận quyền chi tiết (`view`, `create`, `update`, `delete`, `approve`, `export`) theo từng phân hệ (`iam_member_permissions`) kết hợp ẩn/hiện menu (`iam_user_menu_settings`). | Thành viên chỉ thấy các phân hệ có quyền `view = true`; thao tác vượt quyền trên API trả `403 Forbidden`; Super có thể can thiệp hỗ trợ khi cần và mọi hành động can thiệp ghi rõ cờ `actor_is_super = true`. | `API-024`, `API-039`, `TC-085` |
| `FR-051` | `MOD-017` | **Khung Mở rộng Thương mại hóa SaaS:** Quản lý gói thuê bao/hạn mức theo từng Lab (số lượng thành viên, số máy xét nghiệm nối LIS, dung lượng lưu trữ minh chứng, ngày hết hạn gói) để sẵn sàng thương mại hóa mà không cần sửa kiến trúc lõi. | Vượt hạn mức gói trả thông báo rõ ràng `402/403 QUOTA_EXCEEDED` và cho phép Super nâng cấp gói trực tuyến qua `MOD-017`. | `API-037`, `ADR-015`, `TC-082` |

### 4.2. Thiết bị & Vật tư Hóa chất (`MOD-014` — `FR-052`–`FR-055`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-052` | `MOD-014` | **Quản lý Danh mục & Lý lịch Thiết bị Xét nghiệm:** Quản lý thông tin máy (mã thiết bị, serial, hãng/model, khoa phòng, ngày đưa vào sử dụng, trạng thái `ACTIVE`/`MAINTENANCE`/`BROKEN`/`RETIRED`, chu kỳ hiệu chuẩn & bảo trì định kỳ) dùng chung làm nguồn chuẩn cho `MOD-003` IQC, `MOD-002` MV và `MOD-013` LIS. | Đổi trạng thái thiết bị sang `BROKEN`/`MAINTENANCE` hiển thị cảnh báo ngay trên `MOD-003` IQC & cho phép tạo nhanh sự cố `MOD-012` CAPA. | `API-040`, `TC-086` |
| `FR-053` | `MOD-014` | **Theo dõi Bảo trì, Hiệu chuẩn & Sửa chữa Thiết bị:** Ghi nhận nhật ký bảo trì định kỳ, hiệu chuẩn bên ngoài, sửa chữa đột xuất, đính kèm giấy chứng nhận hiệu chuẩn và tự động cập nhật `next_due_date` lên Lịch sự kiện (`MOD-015`). | Trước hạn hiệu chuẩn/bảo trì (mặc định 15 ngày) tự động sinh cảnh báo `WARNING`; quá hạn nâng lên `CRITICAL` trên Trung tâm Cảnh báo. | `API-041`, `TC-086` |
| `FR-054` | `MOD-014` | **Quản lý Danh mục Hóa chất, Thuốc thử & Vật tư Tiêu hao theo Lô:** Theo dõi mã hàng, đơn vị tính, nhà cung cấp, điều kiện bảo quản, định mức tồn kho tối thiểu (`min_stock_qty`) và chi tiết từng lô (`inv_stock_lots`: số lô, số lượng tồn, **`closed_expiry_date`**, **`open_expiry_date`**). | Hiển thị chỉ báo 3 màu HSD (`>30d` Xanh / `1–30d` Vàng / `≤0d` Đỏ) và cảnh báo tồn kho thấp (`qty_on_hand <= min_stock_qty`) vào `MOD-015`. | `API-042`, `TC-087` |
| `FR-055` | `MOD-014` | **Nhật ký Nhập / Xuất / Mở nắp / Hủy & Theo dõi Sử dụng:** Ghi nhận giao dịch kho (`IN`, `OUT`, `OPEN_VIAL`, `DISCARD`, `ADJUST`) tự động tính tồn kho thực tế và ghi `open_expiry_date` khi mở nắp lô hóa chất/thuốc thử. | Không cho xuất vượt tồn kho (`422 INSUFFICIENT_STOCK`); mọi giao dịch bất biến (chỉ điều chỉnh bằng phiếu `ADJUST` có lý do + ghi `audit_events`). | `API-043`, `TC-087` |

### 4.3. Lịch Sự kiện & Trung tâm Cảnh báo 6 Nguồn (`MOD-015` — `FR-056`–`FR-057`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-056` | `MOD-015` | **Lịch Sự kiện Tổng hợp theo Thời gian (`Calendar View`):** Hiển thị lịch theo chế độ Tháng/Tuần/Ngày/Danh sách, tự động đồng bộ sự kiện từ 5 nguồn nghiệp vụ (lịch chạy IQC `iqc_schedules`, hạn nộp EQA `eqa_rounds`, hạn bảo trì/hiệu chuẩn thiết bị `inv_equipment_registry`, hạn hành động CAPA `capa_actions`, hạn đánh giá 2429/rà soát SOP) + cho phép tạo sự kiện nội bộ Lab (`cal_events`). | Lọc được theo loại sự kiện, trạng thái (`UPCOMING`/`OVERDUE`/`DONE`) và người phụ trách; bấm vào sự kiện mở thẳng đối tượng gốc tương ứng. | `API-044`, `API-045`, `TC-088` |
| `FR-057` | `MOD-015` | **Nâng cấp Trung tâm Cảnh báo Tổng hợp lên 6 Nguồn (`Alert Center v2`):** Hợp nhất cảnh báo thời gian thực trên Header & trang `MOD-015` từ đủ **6 nguồn**: (1) Westgard `REJECTION` & Hard-Lock, (2) HSD đóng/mở nắp lô QC & hóa chất, (3) Tồn kho hóa chất/vật tư dưới ngưỡng tối thiểu, (4) Bảo trì/hiệu chuẩn thiết bị đến hạn/quá hạn, (5) Hạn nộp EQA sắp tới, (6) Hành động CAPA & tiêu chí 2429 quá hạn. | Hiển thị phân cấp `CRITICAL`/`WARNING`/`INFO`; hỗ trợ đánh dấu đã xem (`acknowledge`) nhưng chỉ tự đóng cảnh báo khi điều kiện gốc đã được xử lý xong. | `API-031`, `API-045`, `TC-089` |

### 4.4. Báo cáo Thống kê Tổng hợp (`MOD-016` — `FR-058`–`FR-059`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-058` | `MOD-016` | **Tổng hợp Thống kê Hoạt động Đa phân hệ (`Cross-Module BI`):** Tạo báo cáo tổng hợp theo khung thời gian, khoa phòng, thiết bị và danh mục: Tỷ lệ đạt IQC & phân bố Six Sigma (`MOD-003`), Tỷ lệ đạt EQA `Z`/`En` (`MOD-011`), Tiến độ hồ sơ Xác nhận PP (`MOD-002`), Điểm & tỷ lệ đạt 12 chương QĐ 2429 (`MOD-004`), Số lượng & thời gian đóng CAPA (`MOD-012`), Mức tiêu hao hóa chất & tỷ lệ sẵn sàng thiết bị (`MOD-014`). | Toàn bộ biểu đồ dựng bằng `Apache ECharts`, số liệu thống kê khớp 100% với từng phân hệ nguồn và cách ly tuyệt đối theo `tenant_id`. | `API-046`, `TC-090` |
| `FR-059` | `MOD-016` | **Xuất Báo cáo Chuẩn Hóa & Lưu Lịch sử Mẫu Báo cáo:** Xuất báo cáo tổng hợp định kỳ (tháng/quý/năm) ra `Excel (.xlsx)` và `PDF (.pdf)` có tiêu đề Lab, người lập, thời điểm xuất; lưu cấu hình mẫu & lịch sử tệp đã xuất (`rpt_saved_reports`). | Tệp xuất có chữ ký metadata (tên Lab, mã tài khoản, timestamp UTC), không chứa PII bệnh nhân và lưu vết tải xuống vào `MOD-018`. | `API-047`, `TC-091` |

### 4.5. Nâng cấp Liên kết Chéo `2429-BYT`, Văn bản/Tin tức Nội bộ Lab & Nhật ký Hệ thống (`MOD-004`/`008`/`009`/`018` — `FR-060`–`FR-065`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-060` | `MOD-008`, `MOD-009` | **Không gian Văn bản Hành chính & Tin tức Nội bộ theo từng Lab:** Bên cạnh kho Văn bản pháp quy & Tin tức dùng chung toàn hệ thống (Super quản trị), cho phép mỗi Lab đăng tải/quản lý văn bản hành chính nội bộ và thông báo nội bộ riêng trong phạm vi `tenant_id`. | Dữ liệu nội bộ Lab A tuyệt đối không hiển thị ở Lab B; phân tách rõ tab `"Dùng chung toàn hệ thống"` vs `"Nội bộ Lab"`. | `API-021`, `API-022`, `TC-092` |
| `FR-061` | `MOD-004` | **Kỳ Tự đánh giá & Theo dõi Thực hiện `QĐ 2429-BYT` theo Lab:** Cho phép từng Lab tạo kỳ đánh giá 169 tiêu chí (12 chương, 268 điểm, 33 tiêu chí bắt buộc), chấm điểm `Đạt` / `Đạt một phần (1/2 điểm)` / `Không đạt`, tự tính tổng điểm & phân mức chất lượng, và tạo nhanh hồ sơ CAPA (`MOD-012`) cho tiêu chí không đạt. | Tự động tính đúng điểm từng chương, cảnh báo ngay nếu có bất kỳ tiêu chí bắt buộc `(*)`/`(***)` chưa đạt, hỗ trợ xuất bảng tự đánh giá `PL-06`. | `API-048`, `TC-093` |
| `FR-062` | `MOD-002`, `MOD-004` | **Liên kết Chéo 3 Phân hệ Độc lập (`WS-BR-015`–`018`):** Cho phép đính kèm trực tiếp mã hồ sơ `MOD-002` (Xác nhận PP đã chốt), báo cáo tổng hợp `MOD-003` (IQC), kết quả `MOD-011` (EQA) và hồ sơ `MOD-012` (CAPA đã khóa) làm **bằng chứng liên kết** vào từng tiêu chí `2429-BYT` (`qms_2429_assessments`) mà **không gộp cấu trúc hay dữ liệu gốc của 3 phân hệ**. | Xóa liên kết minh chứng không ảnh hưởng bản ghi gốc ở `MOD-002`/`003`/`011`/`012`; bấm vào mã minh chứng điều hướng thẳng về màn hình phân hệ gốc. | `API-048`, `ADR-016`, `TC-093` |
| `FR-063` | `MOD-018` | **Giao diện Tra cứu Nhật ký Hệ thống & Kiểm toán (`System Audit UI`):** Cung cấp màn hình tra cứu tập trung cho mọi sự kiện: đăng nhập/đăng xuất/đăng nhập sai (`sys_auth_sessions_log`), thao tác người dùng, thay đổi dữ liệu (`before_json`/`after_json` dạng diff trực quan), thay đổi cấu hình Lab, thay đổi phân quyền và sự kiện quản trị. | Hỗ trợ lọc đa tiêu chí (khoảng thời gian, tài khoản, phân hệ, hành động, mã đối tượng) với phân trang tốc độ cao (`p95 < 500 ms`). | `API-049`, `API-050`, `TC-094` |
| `FR-064` | `MOD-018` | **Minh bạch Truy vết Phiên Can thiệp của `Super`:** Mọi lần `ACC-001` (Super) chọn Lab (`Lab Switcher`) hoặc thực hiện thay đổi cấu hình/tài khoản trong một Lab đều phải ghi nhận tường minh `actor_is_super = true`, `target_tenant_id`, lý do/ngữ cảnh và hiển thị dấu nhận diện rõ trên `MOD-018`. | Cả Super và Lab Admin (nếu được cấu hình minh bạch) đều truy vết được thời điểm và thay đổi cụ thể, không có thao tác "vô hình". | `API-038`, `API-050`, `TC-095` |
| `FR-065` | `MOD-018` | **Tính Bất biến & Xuất Nhật ký phục vụ Thanh tra ISO 15189:** Cấm tuyệt đối xóa/sửa bản ghi trên `audit_events` và `sys_auth_sessions_log` (kể cả với `ACC-001` Super ở tầng API); cho phép xuất biên bản nhật ký (`CSV`/`PDF` có mã băm SHA-256 kiểm toàn vẹn) phục vụ đánh giá ngoài. | Mọi lệnh `PUT`/`PATCH`/`DELETE` lên nhật ký đều trả `405/403`; tệp xuất kèm checksum SHA-256 và không chứa mật khẩu/token/PII. | `API-049`, `TC-096` |

---

## 5. Yêu cầu Phi chức năng Bổ sung (`NFR-016`–`NFR-020` — Tổng `20` NFR)

| Mã (`NFR`) | Nhóm | Yêu cầu cụ thể (`TO-BE`) | Ngưỡng đo kiểm |
| --- | --- | --- | --- |
| `NFR-016` | Cách ly Đa thuê bao | **Multi-Tenant Zero-Leakage Isolation:** Cưỡng chế cách ly 2 lớp: Middleware xác thực `tenant_id` trên JWT + **PostgreSQL Row-Level Security (RLS)** trên toàn bộ bảng có `tenant_id`. | Kiểm thử tự động IDOR xuyên tenant (`TC-083`): `0` bản ghi rò rỉ trên 100% endpoint `API-001`–`050`. |
| `NFR-017` | Khả năng Mở rộng SaaS | **Commercial Scalability:** Hỗ trợ vận hành đồng thời tối thiểu `200` Lab độc lập (`≥ 2.000` tài khoản thành viên) trên 1 cụm triển khai chuẩn mà không suy giảm thời gian phản hồi cốt lõi. | Kiểm thử tải cô lập trên Staging: truy vấn danh sách/báo cáo theo từng Lab `p95 < 500 ms`. |
| `NFR-018` | Minh bạch Phân quyền | **Strict Least-Privilege & Default-Deny:** Mọi endpoint mới mặc định từ chối (`403`) nếu không khai báo tường minh quyền tài khoản (`ACC-001`/`002`/`003`) và mã quyền chức năng (`iam_member_permissions`). | `100%` endpoint ghi/quản trị có unit test kiểm tra trường hợp thiếu quyền (`TC-085`). |
| `NFR-019` | Tách biệt Biên giới Module | **Independent Module Coupling (`WS-BR-018`):** `MOD-002` (Xác nhận), `MOD-003`/`011` (Nội–Ngoại Kiểm) và `MOD-004` (2429-BYT) giao tiếp qua khóa tham chiếu/service contract sạch, không phụ thuộc vòng (`circular dependency`). | Kiểm tra đồ thị phụ thuộc module backend & frontend: `0` vòng lặp phụ thuộc. |
| `NFR-020` | Toàn vẹn Nhật ký | **Immutable Audit & Sanitized Logs:** Không ghi mật khẩu, JWT, Edge Token hay PII bệnh nhân vào `audit_events` và `sys_auth_sessions_log`; lưu trữ nhật ký tối thiểu theo chính sách lưu hồ sơ ISO (`Q-009`). | Quét tự động log kiểm thử (`TC-096`): `0` bí mật/PII trong log, `0` thao tác sửa/xóa log thành công. |

---

## 6. Bảng Ánh xạ Quy tắc Nghiệp vụ `web-SPEC v1.1` (`WS-BR-001`–`WS-BR-018`)

*(Bảo toàn nguyên vẹn 18 quy tắc cốt lõi từ Mục 7 của `web-SPEC.rtf`, dùng tiền tố `WS-BR-XXX` để không trùng với `BR-001`–`BR-018` `AS-IS` của XN360 tại `FUNCTION_AND_RULE_CATALOG.md`.)*

| Mã gốc (`web-SPEC`) | Nội dung Quy tắc (`USER_SPECIFIED`) | Ánh xạ Thiết kế `TO-BE Unified v2.0` |
| --- | --- | --- |
| `WS-BR-001` | Hệ thống có 03 loại tài khoản chính (`Super`, `Lab`, `Thành viên Lab`) | `ACC-001`/`002`/`003` + cột `account_tier` trên `iam_users` (`ADR-014`) |
| `WS-BR-002` | Super là tài khoản có quyền quản trị cao nhất | `ACC-001` (`SUPERADMIN`), toàn quyền quản trị hệ thống & phê duyệt Lab (`FR-047`) |
| `WS-BR-003` | Một tài khoản Lab chỉ quản trị một Lab | Ràng buộc `UNIQUE (owner_user_id)` trên `saas_tenants` (`FR-046`) |
| `WS-BR-004` | Lab mới phải được Super phê duyệt | Trạng thái khởi tạo `LAB-01 (Pending)` → `LAB-02/04` bởi `ACC-001` (`FR-046`, `FR-047`) |
| `WS-BR-005` | Tài khoản Lab đồng thời là Admin của Lab | `ACC-002` có vai trò `ADMIN` và là thành viên mặc định thuộc `tenant_id` đó (`ADR-014`) |
| `WS-BR-006` | Thành viên được tạo bởi tài khoản Lab | `API-039` cho phép `ACC-002` tạo `ACC-003` (Super chỉ can thiệp khi hỗ trợ) (`FR-050`) |
| `WS-BR-007` | Thành viên chỉ thuộc một Lab được phân công | `tenant_id NOT NULL` cố định trên `iam_users` với `ACC-003`, cấm đổi Lab (`FR-049`) |
| `WS-BR-008` | Quyền thành viên do tài khoản Lab thiết lập | Ma trận `iam_member_permissions` + `iam_user_menu_settings` (`FR-050`) |
| `WS-BR-009` | Các Lab hoạt động độc lập | Cấu hình `config_json`, danh mục, dữ liệu & trạng thái tách biệt theo Lab (`FR-048`) |
| `WS-BR-010` | Dữ liệu các Lab phải được cách ly | PostgreSQL RLS + JWT `tenant_id` claim trên toàn bộ bảng nghiệp vụ (`NFR-016`) |
| `WS-BR-011` | Super có thể lựa chọn Lab khi đăng nhập | Luồng `Lab Switcher` qua `API-038` + lưu vết `iam_super_lab_sessions` (`FR-049`, `FR-064`) |
| `WS-BR-012` | Lab và thành viên được tự động chuyển đến Lab tương ứng | Auto-routing sau xác thực tại `API-001` (`FR-049`) |
| `WS-BR-013` | Các phân hệ nghiệp vụ sử dụng khung cấu trúc chung | 18 phân hệ chuẩn `MOD-001`–`018` chung nền tảng, tùy biến cấu hình & dữ liệu riêng (`FR-048`) |
| `WS-BR-014` | Kiến trúc phải hỗ trợ mở rộng thương mại hóa | Quản lý gói thuê bao, hạn mức, đăng ký & vòng đời Lab (`FR-051`, `ADR-015`) |
| `WS-BR-015` | Xác nhận là phân hệ nghiệp vụ kỹ thuật chuyên sâu về QLCL xét nghiệm | `MOD-002` đầy đủ 8 chuẩn CLSI/ISO (`CALC-009`–`022`), không phải xác nhận hành chính |
| `WS-BR-016` | Xác nhận có mối liên hệ nghiệp vụ với Nội – Ngoại Kiểm | Liên kết chéo dữ liệu `MOD-002 ↔ MOD-003/MOD-011` (`FR-062`, `ADR-016`) |
| `WS-BR-017` | Xác nhận có mối liên hệ nghiệp vụ với 2429-BYT | Đính kèm hồ sơ `MOD-002` làm minh chứng tiêu chí `qms_2429_assessments` (`FR-062`) |
| `WS-BR-018` | Xác nhận, Nội – Ngoại Kiểm và 2429-BYT vẫn là ba phân hệ độc lập | Tách độc lập menu, service, bảng CSDL & vòng đời (`ADR-016`, `NFR-019`) |

---

## 7. Tổng hợp Quy mô Đặc tả Toàn Hệ thống `XN360-Rebuild Unified v2.0`

| Thành phần Đặc tả | Trước `RL-025` (`XN360`) | Sau `RL-025` (`+ QCLab`) | **Sau `RL-026` (`Unified v2.0` — Đủ 3 Phiên bản)** | Tài liệu Tham chiếu Chính |
| --- | --- | --- | --- | --- |
| **Phân hệ (`MOD`)** | `10` (`MOD-001`–`010`) | `13` (`+MOD-011`–`013`) | **`18`** (`MOD-001`–`018`) | Tài liệu này (Mục 3) |
| **Yêu cầu Chức năng (`FR`)** | `25` (`FR-001`–`025`) | `45` (`+FR-026`–`045`) | **`65`** (`FR-001`–`065`) | `IQC_MVP`, `MV_EP15`, `QCLAB_MERGED`, Tài liệu này |
| **Yêu cầu Phi chức năng (`NFR`)** | `10` (`NFR-001`–`010`) | `15` (`+NFR-011`–`015`) | **`20`** (`NFR-001`–`020`) | `IQC_MVP`, `QCLAB_MERGED`, Tài liệu này |
| **Động cơ Tính toán (`CALC`)** | `22` (`CALC-001`–`022`) | `28` (`+CALC-023`–`028`) | **`28`** (`CALC-001`–`028` + `TV-001`–`028`) | `IQC_MVP`, `MV_EP15`, `MOD-002_PHASE6B`, `QCLAB_MERGED` |
| **Hợp đồng API (`API`)** | `22` (`API-001`–`022`) | `35` (`+API-023`–`035`) | **`50`** (`API-001`–`050`) | `06_API_Analysis/TO_BE_API_CONTRACTS.md` |
| **Quyết định Kiến trúc (`ADR`)** | `9` (`ADR-001`–`009`) | `13` (`+ADR-010`–`013`) | **`16`** (`ADR-001`–`016`, đều `PROPOSED`) | `08_Technical_Architecture/INDEPENDENT_ARCHITECTURE.md` |
| **Lược đồ CSDL `PostgreSQL`** | `19` bảng | `31` bảng (`+12`) | **`43` bảng** (`+12` bảng `#32`–`#43`) | `05_Data_Architecture/DATA_ENTITY_CATALOG.md` |
| **Kịch bản Kiểm thử (`TC`)** | `64` (`TC-001`–`064`) | `80` (`+TC-065`–`080`) | **`96`** (`TC-001`–`096`) | `09_Testing/BLACK_BOX_COMPARISON_FRAMEWORK.md` |
