# QCLAB MERGED MODULES SPECIFICATION — Đặc tả Hợp nhất Năng lực `QC Lab Manager Pro` vào `XN360-Rebuild` (`TO-BE / PROPOSED`)

- **Phiên bản / Phiên tạo:** `v1.0` (`2026-11-27` — `RL-025`, `TO-BE MERGE DESIGN`)
- **Chính sách áp dụng:** **`ZERO-CODE / DOCUMENTATION-FIRST`**, **`CLEAN-ROOM INDEPENDENT RECONSTRUCTION`** (`0` mã nguồn ứng dụng, chưa tạo `app/`, bảo toàn 100% tách bạch hồ sơ khảo sát `AS-IS` của XN360 tại `01_Research/` & `11_Evidence/`).
- **Nguồn hợp nhất thiết kế (`TO-BE`):** Tài liệu kỹ thuật [tai-lieu-ky-thuat-toan-dien-qclab-manager.docx](file:///E:/HUNG/D%E1%BB%B1%20%C3%81n%20M%E1%BB%9Bi/tai-lieu-ky-thuat-toan-dien-qclab-manager.docx) (mô tả kiến trúc & nghiệp vụ `QC Lab Manager Pro`, nguồn nội bộ do chủ dự án cung cấp) kết hợp các tiêu chuẩn quốc tế công khai **`ISO 15189:2022`**, **`ISO 13528:2022`**, **`CLSI C24-Ed4`** và **Westgard QC**.
- **Mô hình nền tảng đích đã chốt với chủ dự án (`RL-025`):** **Web-First (`React + TypeScript + Apache ECharts` / `Python + FastAPI` / `PostgreSQL + SQLAlchemy` / `NumPy + SciPy`)** + **Local LIS Edge Bridge** (`RS232/COM`, `TCP/IP`, `ASTM`/`HL7`) & hỗ trợ **Optional Local-First Offline/LAN Sync** khi phòng xét nghiệm yêu cầu hoạt động liên tục 24/7 khi mất mạng.

> **Nguyên tắc tách biệt `AS-IS` vs `TO-BE` (`MASTER_PROMPT.md` Mục 8.2):**
> Toàn bộ 3 phân hệ mới (`MOD-011`–`MOD-013`) và các tính năng nâng cấp dưới đây đều gắn nhãn **`[TO-BE EXTENSION — MERGED FROM QCLAB]`**. Chúng **KHÔNG thuộc hiện trạng `AS-IS` của website XN360** và không làm thay đổi bất kỳ chỉ số độ phủ khảo sát `AS-IS` nào của `MOD-001`–`MOD-010`.

---

## 1. Ma trận Hợp nhất Năng lực: `XN360` vs `QC Lab Manager Pro` → `XN360-Rebuild Unified (TO-BE)`

| Miền nghiệp vụ / Kỹ thuật | Hiện trạng `XN360` (`AS-IS` đã khảo sát) | Năng lực từ `QC Lab Manager Pro` | Thiết kế Hợp nhất `XN360-Rebuild Unified` (`TO-BE`) |
| --- | --- | --- | --- |
| **Nền tảng & Triển khai** | Web SPA+SSR (`Cloudflare APAC`), cần kết nối internet | Desktop Enterprise (`PySide6 + SQLite`), đồng bộ LAN `PostgreSQL`, khóa `HWID` | **Web-First (`React + FastAPI + PostgreSQL`)** + **Local LIS Edge Bridge** (Windows service/CLI nhẹ) & chế độ **Optional Edge Offline Sync** (`ADR-010`, `ADR-011`, `ADR-013`) |
| **Xác thực, RBAC & Audit** | Tài khoản đơn dùng chung Lab (`Q-006`), `PBKDF2-SHA256`, không thấy ma trận quyền | **RBAC 5 cấp** (`SUPERADMIN`, `ADMIN`, `QA`, `TRUONG_KHOA`, `VIEWER`), `user_menu_settings`, `enforce_viewer_mode`, Audit JSON `old_value`/`new_value` + IP | **`OAuth2/OIDC + RBAC 5 cấp`** chuẩn hóa theo `tenant_id`, tùy biến hiển thị menu theo tài khoản, khóa toàn cục nút ghi cho `VIEWER`, sổ `audit_events` `INSERT`-only lưu `before_json`/`after_json` + IP (`ADR-012`) |
| **Danh mục & Lô chuẩn (`MOD-003`)** | 5 danh mục phẳng (`Xét nghiệm`, `Thiết bị`, `PP`, `Mẫu QC & lô`, `Chuỗi`), theo dõi HSD chung | Cây 4 cấp (`Department → Analyte → Lot → LotDetail L1–3`), **Closed Expiry & Open Expiry**, cảnh báo 3 mức màu (`>30d` Xanh / Vàng / Đỏ) | Bổ sung phân cấp `Department` tùy chọn, tách rõ `closed_expiry_date` & `open_expiry_date` (`iqc_qc_lots`), widget `ExpiryBanner` 3 màu & tích hợp `AlertService` (`FR-026`) |
| **Nội kiểm IQC (`MOD-003`)** | 5 bước `CLSI C24`, 12 quy tắc Westgard (`1_2s`..`12_x̄`), biểu đồ SDI, Sigma | Nhập 3 mức (lưới/Excel/LIS), **Lập lịch chạy IQC**, **Hard-Lock** khóa duyệt KQ bệnh nhân, **7T**, **Across-Level (`R-4s`/`2-2s`)**, **Quy tắc động theo Sigma**, **Tabular CUSUM (`k=0.5, h=2.7`)**, **Youden Plot**, **OPSpecs**, xuất sổ Excel đa sheet nhúng biểu đồ L-J + PDF | Hợp nhất đầy đủ vào động cơ `calc-engine` (`NumPy/SciPy`) và UI `Apache ECharts`: giữ quy trình 5 bước trực quan của XN360, bổ sung `CALC-023`–`026`, lịch chạy IQC, cờ **Hard-Lock**, Youden/OPSpecs & xuất sổ ISO Excel/PDF (`FR-027`–`031`) |
| **Xác nhận Phương pháp (`MOD-002`)** | 8 chuẩn CLSI/ISO (`EP15-A3`, `ISO/TS 20914`, `EP06`, `EP28`, `EP17`, `EP12`, `EP09`, `EP26/31`) | Hồi quy `Passing-Bablok`, `Deming` (trong `SciPy`/`NumPy`) | Giữ trọn bộ `CALC-009`–`022` của `XN360-Rebuild` (bao phủ đủ 8 chuẩn, gồm `Passing-Bablok` & `Deming` tại `CALC-021`) |
| **Ngoại kiểm EQA (`MOD-011` MỚI)** | Không có trên XN360 | **`EQAService` chuẩn `ISO 13528`**: vòng đời mẫu RIQAS/CAP/TTKC, tính `Z-score/SDI`, `%Bias`, **`En` score** | Bổ sung phân hệ **`MOD-011` (`[TO-BE EXTENSION]`)**: quản lý chương trình/đợt/kết quả EQA, tính `CALC-027`–`028`, cảnh báo hạn nộp & liên kết tự động tạo sự cố CAPA khi `|Z| ≥ 3.0` hoặc `|En| > 1.0` (`FR-032`–`034`) |
| **Sự cố & CAPA (`MOD-012` MỚI)** | Chỉ có ô `Ghi chú khắc phục` đơn giản ở Bước 4 `#qc` | **`CapaService` chuẩn `ISO 15189` 4 bước**: ghi nhận rủi ro 4 cấp (`Low`/`Medium`/`High`/`Critical`), RCA **5M**, Correction + Corrective Action, đánh giá hiệu quả, ký duyệt điện tử & **Lock CAPA** | Bổ sung phân hệ **`MOD-012` (`[TO-BE EXTENSION]`)**: quy trình CAPA 4 bước khép kín, tạo tự động/thủ công từ vi phạm IQC (`MOD-003`) hoặc lỗi EQA (`MOD-011`) hoặc đánh giá QĐ 2429 (`MOD-004`), khóa cứng bất biến sau phê duyệt (`FR-035`–`038`) |
| **Tích hợp Thiết bị & LIS (`MOD-013` MỚI)** | Không có trên XN360 (chỉ nhập tay / dán Excel) | `SerialLineDriver` (RS232), `TcpLineDriver` (LAN), hộp đen `device_messages` (`PENDING`), `ASTMParser`/`HL7`, `device_test_maps` → tự sinh `IQCRun` | Bổ sung phân hệ **`MOD-013` (`[TO-BE EXTENSION]`)**: **Local LIS Edge Bridge** đọc COM/TCP tại phòng lab, lưu hộp đen cục bộ chống mất gói tin, đẩy lên API `/api/v1/lis/messages`, giải mã `ASTM`/`HL7` & ánh xạ `lis_device_test_maps` → tự động tạo `iqc_runs`/`iqc_measurements` (`FR-039`–`042`) |
| **Cảnh báo & Báo cáo Tổng hợp** | Không có trung tâm cảnh báo chung | **`AlertService`** 4 nguồn (Westgard, HSD lô, bảo trì, hạn EQA); `ReportService` Excel L-J + PDF | Hợp nhất **Trung tâm Cảnh báo 4 nguồn** vào thanh Header toàn hệ thống (`MOD-001`) + xuất sổ QC Excel/PDF chuẩn ISO (`FR-043`–`044`) |
| **Offline / LAN Sync (Tùy chọn)** | Không hỗ trợ offline | `SyncService` Push/Pull Watermark 30s + `Ghost Cleaning` (`is_deleted = 1`) + `connect_timeout=5` | Hỗ trợ **Optional Edge Offline Sync** trên **LIS Edge Bridge / Local Workstation** qua `API-034`–`035` (`edge_sync_states`) đảm bảo vận hành 24/7 khi mất internet (`FR-045`, `ADR-011`) |
| **Phân hệ Tri thức (`MOD-004`–`010`)** | ISO 15189/2429, Tiêu bản, Thư viện XN, 3D, Văn bản, Tin tức, Bài viết | Không có | Giữ nguyên lộ trình Clean-Room Pha 6C của `XN360-Rebuild` (liên kết đánh giá `MOD-004` QĐ 2429 sang `MOD-012` CAPA) |

---

## 2. Danh mục Yêu cầu Chức năng Hợp nhất (`FR-026`–`FR-045` — `[TO-BE EXTENSION]`)

### 2.1. Nâng cấp `MOD-003` IQC (Kế thừa `QC Lab Manager Pro` — `FR-026`–`FR-031`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`CALC`/`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-026` | `MOD-003` | **Quản lý Hạn dùng Đóng/Mở nắp & Cảnh báo 3 màu:** Theo dõi tách bạch `closed_expiry_date` và `open_expiry_date` cho từng lô QC (`iqc_qc_lots`) kèm `ExpiryBanner` 3 mức: Xanh (`> 30` ngày), Vàng (`1–30` ngày), Đỏ (`≤ 0` ngày / đã hết hạn). | Cảnh báo hiển thị tức thời trên Bước 1–3 và đẩy vào Trung tâm Cảnh báo (`FR-043`); không cho chọn lô đã hết hạn làm lô mặc định nếu chưa xác nhận ghi đè có lý do. | `API-006`, `API-031`, `TC-068` |
| `FR-027` | `MOD-003` | **Lập lịch chạy IQC (`IQC Schedule`) & Cơ chế Khóa cứng (`Hard-Lock`):** Cho phép cấu hình chu kỳ chạy IQC theo ca/ngày/tuần/tháng cho từng máy/xét nghiệm (`iqc_schedules`) và cung cấp cờ/API trạng thái **Hard-Lock** báo cho LIS/quy trình nội bộ khi ca hiện tại chưa hoàn tất IQC đạt Westgard. | Khi bật `hard_lock_enabled = true` và ca hiện tại chưa có lượt chạy `PASS` (hoặc còn lỗi `REJECTION` chưa mở CAPA/xác nhận lại), endpoint `API-025` trả `release_allowed: false` kèm danh sách chuỗi chưa đạt. | `API-025`, `TC-067` |
| `FR-028` | `MOD-003` | **Mở rộng Động cơ Westgard (`7T` & Đánh giá Chéo Mức `Across-Level Within-Run`):** Bổ sung quy tắc xu hướng **`7T`** (7 điểm liên tiếp tăng dần đều hoặc giảm dần đều) và hàm đánh giá đa mức chéo trong cùng lượt chạy (`R_4s` chéo mức khi `Z_max - Z_min ≥ 4.0`, `2_2s` chéo mức khi ≥2 mức cùng `> +2SD` hoặc cùng `< -2SD`). | Chạy tự động cùng 12 quy tắc hiện có trong `API-009` khi cấu hình bật; tách rõ nhãn `WITHIN_LEVEL` vs `ACROSS_LEVEL` trong `iqc_violations`. | `CALC-023`, `API-009`, `TC-065` |
| `FR-029` | `MOD-003` | **Chọn Quy tắc Động theo Six Sigma (`Sigma-Metrics Selection`):** Tự động đề xuất/áp dụng bộ quy tắc Westgard tối ưu theo giá trị Sigma đo được của chuỗi (`≥6.0`: `1_3s`; `5.0–<6.0`: `1_3s, 2_2s, R_4s`; `4.0–<5.0`: `+4_1s`; `<4.0`: toàn bộ bộ luật phòng thủ + tăng tần suất QC). | Trả về tường minh trong `API-013` và cho phép `LAB_LEAD`/`TRUONG_KHOA` áp dụng trực tiếp làm cấu hình hiệu lực của chuỗi (có ghi `audit_events`). | `CALC-024`, `API-013`, `TC-066` |
| `FR-030` | `MOD-003` | **Thuật toán Tabular CUSUM (`k = 0.5, h = 2.7`):** Tính chuỗi lũy kế độ lệch dịch chuyển dương `S+` và âm `S-` trên từng chuỗi IQC để cảnh báo sớm hiện tượng trôi hệ thống trước khi vi phạm `10_x`. | Khi `S+ > h` hoặc `S- > h`, gắn cờ cảnh báo `CUSUM_SHIFT` kèm đồ thị CUSUM tùy chọn trên Bước 4 (`Apache ECharts`). | `CALC-025`, `API-026`, `TC-066` |
| `FR-031` | `MOD-003` | **Biểu đồ `Youden Plot` & `OPSpecs Chart` + Xuất Sổ Nội kiểm Excel/PDF chuẩn ISO:** Dựng biểu đồ Youden 2 mức nồng độ (phân tách sai số ngẫu nhiên vs hệ thống) và biểu đồ OPSpecs (`%Bias` vs `%CV` ứng với `TEa%` & số lặp `N`) bằng `Apache ECharts`; xuất Sổ nội kiểm tháng Excel đa sheet (nhúng biểu đồ L-J + tô màu vi phạm) và báo cáo PDF. | Tọa độ Youden & vùng vận hành OPSpecs khớp test vector `TV-026`; tệp `.xlsx`/`.pdf` tải xuống đầy đủ thống kê `Mean`, `SD`, `CV%`, `SDI` và chữ ký điện tử người soát xét. | `CALC-026`, `API-026`, `TC-066` |

### 2.2. Phân hệ Mới `MOD-011` — Ngoại kiểm EQA (`ISO 13528` — `FR-032`–`FR-034`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`CALC`/`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-032` | `MOD-011` | **Quản lý Chương trình & Đợt Ngoại kiểm (EQA Lifecycle):** Quản lý nhà cung cấp ngoại kiểm (`RIQAS`, `CAP`, `TT Kiểm chuẩn HN/TPHCM`...), mã chương trình, chu kỳ đợt mẫu (`eqa_programs`, `eqa_rounds`), ngày nhận mẫu, hạn nộp kết quả và ngày công bố báo cáo. | Nhắc hạn nộp EQA tự động vào Trung tâm Cảnh báo (`FR-043`) trước hạn cấu hình (mặc định 3 ngày). | `API-027`, `TC-071` |
| `FR-033` | `MOD-011` | **Nhập kết quả & Đánh giá Tự động theo `ISO 13528`:** Nhập giá trị đo của PXN (`X`), giá trị ấn định (`Mean_target`), `SD_target`, độ không đảm bảo đo mở rộng (`U_lab`, `U_ref`); tự động tính `Z-score/SDI`, `%Bias` và điểm **`En`** (`CALC-027`, `CALC-028`). | Phân loại tự động: `|Z| < 2.0` (`PASS`), `2.0 ≤ |Z| < 3.0` (`WARNING`), `|Z| ≥ 3.0` (`FAIL`); `|En| ≤ 1.0` (`PASS`), `|En| > 1.0` (`FAIL`); sai số tính toán `< 1e-6` so với `TV-027`/`TV-028`. | `CALC-027`, `CALC-028`, `API-028`, `TC-071`, `TC-072` |
| `FR-034` | `MOD-011` | **Liên kết EQA → CAPA & Xu hướng EQA đa đợt:** Khi kết quả EQA có kết luận `WARNING`/`FAIL`, cung cấp nút tạo nhanh hồ sơ Sự cố & CAPA (`MOD-012`) điền sẵn ngữ cảnh đợt mẫu/chỉ số `Z`/`%Bias`/`En`; vẽ biểu đồ xu hướng `Z-score` qua các đợt. | Hồ sơ CAPA sinh ra liên kết trực tiếp `source_type = 'EQA'`, `source_ref_id = eqa_result_id` và truy vết ngược được từ trang EQA. | `API-028`, `API-029`, `TC-072` |

### 2.3. Phân hệ Mới `MOD-012` — Quản lý Sự cố & CAPA 4 Bước (`ISO 15189` — `FR-035`–`FR-038`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`CALC`/`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-035` | `MOD-012` | **Bước 1 — Ghi nhận Sự cố & Phân loại Rủi ro 4 Cấp:** Tạo sự cố không phù hợp từ 4 nguồn (`IQC`, `EQA`, `AUDIT_2429`, `MANUAL`) kèm mức rủi ro (`LOW`, `MEDIUM`, `HIGH`, `CRITICAL`), mô tả sự cố (qua bộ lọc chặn PII) và thời điểm phát hiện. | Mọi sự cố mới sinh mã truy vết duy nhất (`NC-YYYY-NNNN`), trạng thái khởi tạo `OPEN`, lưu vết `audit_events`. | `API-029`, `TC-073` |
| `FR-036` | `MOD-012` | **Bước 2 & 3 — Phân tích Nguyên nhân Gốc rễ (`RCA 5M`) & Kế hoạch Khắc phục/Phòng ngừa:** Ghi nhận phân tích theo 5 nhóm **`5M`** (`Man`, `Machine`, `Material`, `Method`, `Milieu`), tách biệt rõ **Khắc phục tức thời (`Correction`)** với **Hành động phòng ngừa dài hạn (`Corrective Action`)**, người phụ trách và thời hạn hoàn thành (`capa_actions`). | Không cho chuyển sang trạng thái `PENDING_VERIFICATION` nếu thiếu nhóm RCA 5M hoặc chưa có ít nhất 1 hành động khắc phục. | `API-029`, `TC-073` |
| `FR-037` | `MOD-012` | **Bước 4 — Đánh giá Hiệu quả, Đính kèm Minh chứng, Ký duyệt Điện tử & Khóa cứng (`Lock CAPA`):** Cho phép `QA`/`TRUONG_KHOA` đánh giá hiệu quả, đính kèm biên bản minh chứng (Object Storage) và thực hiện phê duyệt điện tử khóa cứng hồ sơ (`status = 'LOCKED'`, lưu `locked_hash` SHA-256). | Sau khi `LOCKED`, mọi yêu cầu `PUT`/`PATCH`/`DELETE` trên sự cố & hành động liên quan đều bị từ chối cứng `409 Conflict` ở cả API lẫn tầng CSDL (trigger/constraint). | `API-030`, `TC-074` |
| `FR-038` | `MOD-012` | **Đồng bộ Quyền RBAC 5 Cấp & `user_menu_settings` (`MOD-001`):** Chuẩn hóa 5 vai trò **`SUPERADMIN`, `ADMIN`, `QA`, `TRUONG_KHOA`, `VIEWER`**; hỗ trợ ẩn/hiện menu theo từng tài khoản (`iam_user_menu_settings`); áp dụng cơ chế khóa giao diện & API chỉ đọc tuyệt đối cho `VIEWER`. | Tài khoản `VIEWER` nhận `403 Forbidden` trên mọi endpoint ghi (`POST`/`PUT`/`PATCH`/`DELETE`) và UI ẩn/vô hiệu hóa toàn bộ nút Thêm/Sửa/Xóa/Phê duyệt/Xuất quản trị. | `API-023`, `API-024`, `TC-069`, `TC-070` |

### 2.4. Phân hệ Mới `MOD-013` — Tích hợp Thiết bị, LIS Edge Bridge, Cảnh báo & Edge Sync (`FR-039`–`FR-045`)

| Mã (`FR`) | Phân hệ | Yêu cầu chức năng (`TO-BE`) | Tiêu chí chấp nhận (Acceptance Criteria) | Truy vết (`CALC`/`API`/`TC`) |
| --- | --- | --- | --- | --- |
| `FR-039` | `MOD-013` | **Trình thu nhận Thiết bị Cục bộ (`LIS Edge Bridge`):** Dịch vụ nhẹ chạy tại máy trạm/máy chủ LAN của PXN hỗ trợ đọc cổng nối tiếp **COM / RS232** (`pyserial`) và lắng nghe **TCP/IP Socket** từ máy xét nghiệm, đẩy gói tin thô qua HTTPS TLS 1.3 (xác thực bằng **Signed Edge Device Token**) lên `API-032`. | Hoạt động độc lập với trình duyệt web; khi mất kết nối internet/server, lưu đệm cục bộ vào SQLite của Edge Bridge và tự đẩy lại ngay khi có mạng (zero message loss). | `API-032`, `ADR-010`, `TC-075` |
| `FR-040` | `MOD-013` | **Lưu vết Hộp đen (`lis_device_messages`):** Mọi gói tin thô nhận từ máy xét nghiệm lập tức lưu nguyên trạng với trạng thái `PENDING` (kèm checksum & timestamp) trước khi giải mã, đảm bảo đối soát ngược 100%. | Gói tin lỗi định dạng chuyển sang `ERROR` kèm lý do chi tiết và cho phép nạp lại (`replay`) sau khi sửa ánh xạ, không làm mất bản tin gốc. | `API-032`, `TC-075` |
| `FR-041` | `MOD-013` | **Bộ giải mã Đa giao thức (`ASTM E1394` & `HL7 v2.x`) & Bộ lọc Chặn PII Bệnh nhân:** Bóc tách `H` (Header), `O` (Order — chỉ lấy mã QC ẩn danh `SampleID`), `R` (Result — mã xét nghiệm, kết quả số, đơn vị), `L` (Terminator); **bỏ qua hoặc chặn ngay** bản tin chứa dữ liệu bệnh nhân thật không thuộc mẫu QC. | Giải mã chính xác 100% khung bản tin ASTM (loại `STX`/`ETX`/kiểm tra checksum) & HL7 `OBX` cho mẫu QC tổng hợp; từ chối/cách ly mọi bản tin không khớp `qc_sample_pattern`. | `API-032`, `TC-076` |
| `FR-042` | `MOD-013` | **Ánh xạ Mã Thiết bị (`lis_device_test_maps`) & Tự động tạo Lượt chạy IQC:** Quản lý bảng ánh xạ `(instrument_id, device_test_code, qc_sample_code)` → `(chain_id, level_no)` để tự động sinh `iqc_runs` + `iqc_measurements` và chạy đánh giá Westgard tức thời. | Khi nhận bản tin QC hợp lệ có ánh xạ khớp, hệ thống tự tạo điểm đo & đánh giá Westgard trong `< 2 giây`; bản tin chưa có ánh xạ chuyển `UNMAPPED` để `LAB_LEAD` cấu hình bổ sung. | `API-033`, `TC-076` |
| `FR-043` | `MOD-001` | **Trung tâm Cảnh báo 4 Nguồn (`AlertService`):** Tổng hợp cảnh báo thời gian thực trên Header từ 4 nguồn: (1) Vi phạm Westgard `REJECTION` chưa xử lý, (2) Lô QC sắp/đã hết hạn (`Closed`/`Open Expiry`), (3) Lịch bảo trì/chạy IQC quá hạn, (4) Hạn nộp EQA sắp tới. | Hiển thị bộ đếm theo mức độ (`CRITICAL`/`WARNING`/`INFO`), bấm vào điều hướng thẳng tới đối tượng xử lý và tự đóng cảnh báo khi nguyên nhân được giải quyết. | `API-031`, `TC-077` |
| `FR-044` | `MOD-001` | **Nhật ký Kiểm toán JSON Đầy đủ (`Audit Trail ISO 15189`):** Mở rộng `audit_events` lưu đủ ảnh trước/sau (`before_json`, `after_json`), `actor_id`, `role_code`, `source_ip`, `timestamp_utc` cho mọi thao tác thêm/sửa/xóa/phê duyệt CAPA/khóa hồ sơ. | Tra cứu lọc được theo người dùng, phân hệ, mã đối tượng và khung thời gian qua `API-003`; bảng `audit_events` cấm `UPDATE`/`DELETE` ở tầng quyền DB. | `API-003`, `TC-070` |
| `FR-045` | `MOD-013` | **Đồng bộ Tăng dần Tùy chọn cho Trạm Offline/LAN (`Edge Incremental Sync`):** Cung cấp cặp endpoint `Push` (`sync_flag != 0`, idempotent merge theo `UUID` + `version`) và `Pull` (Watermark `updated_at_utc > last_pull_time` + **Ghost Cleaning** cờ `is_deleted = 1`) cho các PXN triển khai trạm Local-First LAN/Edge Bridge. | Đồng bộ chỉ truyền bản ghi thay đổi (delta), xử lý xung đột phiên bản có kiểm soát (`409` kèm bản ghi mới nhất), và dọn sạch bản ghi xóa mềm trên máy trạm ở lần Pull kế tiếp. | `API-034`, `API-035`, `ADR-011`, `TC-078`, `TC-079`, `TC-080` |

---

## 3. Yêu cầu Phi chức năng Bổ sung (`NFR-011`–`NFR-015`)

| Mã (`NFR`) | Nhóm | Yêu cầu cụ thể (`TO-BE`) | Ngưỡng đo kiểm |
| --- | --- | --- | --- |
| `NFR-011` | Liên tục vận hành | **Zero-Loss LIS Ingestion & Offline Continuity:** Edge Bridge cục bộ lưu hàng đợi SQLite WAL khi mất kết nối server; `connect_timeout ≤ 5s` không làm treo giao diện hay tiến trình đọc cổng COM/TCP. | Giả lập ngắt mạng 30 phút vẫn nhận đủ 100% bản tin ASTM và tự đồng bộ lại không trùng lặp (`TC-075`, `TC-078`). |
| `NFR-012` | Bảo mật & RBAC | **Cưỡng chế RBAC 5 cấp 2 lớp (UI + API):** Mọi quyền ghi kiểm tra bắt buộc ở tầng FastAPI dependency + PostgreSQL RLS theo `tenant_id`; tài khoản `VIEWER` bị khóa tuyệt đối mọi thao tác ghi và xuất dữ liệu nhạy cảm. | 100% endpoint ghi trả `403` với token `VIEWER` (`TC-069`). |
| `NFR-013` | Toàn vẹn kiểm toán | **Tính bất biến Hồ sơ CAPA & Audit Trail:** Bản ghi `audit_events` và hồ sơ CAPA ở trạng thái `LOCKED` được bảo vệ bằng khóa ứng dụng + trigger PostgreSQL chống `UPDATE`/`DELETE`. | Cố tình sửa CAPA đã khóa trả `409 Conflict` (`TC-074`). |
| `NFR-014` | Khả năng chịu lỗi | **Cô lập lỗi theo phân hệ (Defensive Isolation):** Frontend sử dụng React Error Boundary cho từng phân hệ/widget; Backend cô lập lỗi parser LIS từng bản tin để lỗi 1 máy xét nghiệm không ảnh hưởng các máy khác hoặc luồng IQC chính. | 1 gói tin ASTM hỏng chỉ đánh dấu `ERROR` cho bản tin đó, các bản tin tiếp theo vẫn xử lý bình thường (`TC-076`). |
| `NFR-015` | Bảo vệ dữ liệu y tế | **Cấm lưu PII bệnh nhân trên LIS Bridge:** Bộ giải mã ASTM/HL7 chỉ chấp nhận mẫu khớp danh sách mã mẫu QC (`qc_sample_code`) đã đăng ký; tự động loại bỏ phân đoạn `P` (Patient segment) trước khi lưu hộp đen. | 0 trường PII bệnh nhân (tên, ngày sinh, mã BN) được ghi vào `lis_device_messages` (`TC-076`). |

---

## 4. Đặc tả Toán học Bổ sung & Test Vectors (`CALC-023`–`CALC-028` & `TV-023`–`TV-028`)

*(Toàn bộ tính toán thực thi ở `IEEE 754 float64` trong `calc-engine` độc lập bằng `NumPy + SciPy`, chỉ làm tròn ở tầng hiển thị.)*

### `CALC-023` — Quy tắc Xu hướng `7T` & Đánh giá Đa mức Chéo (`Across-Level Within-Run`)
- **Công thức:**
  - **`7T` (Within-Level):** Với 7 điểm hợp lệ liên tiếp $x_{t-6}, \dots, x_t$ của cùng chuỗi & mức: vi phạm `7T` khi thỏa mãn nghiêm ngặt $x_{t-6} < x_{t-5} < \dots < x_t$ (tăng liên tiếp) HOẶC $x_{t-6} > x_{t-5} > \dots > x_t$ (giảm liên tiếp).
  - **`R_4s` Across-Level (Within-Run):** Với tập các mức $L$ chạy trong cùng 1 lượt `(run_id, chain_id)` có $|L| \ge 2$: vi phạm khi $\max_{l \in L}(Z_l) - \min_{l \in L}(Z_l) \ge 4.0$ (và ít nhất 1 mức vượt $+2SD$, 1 mức dưới $-2SD$ theo quy ước chuẩn Westgard hoặc theo cấu hình nghiêm ngặt chênh $\ge 4.0SD$ từ `QC Lab Manager Pro`).
  - **`2_2s` Across-Level (Within-Run):** Với $|L| \ge 2$ mức trong cùng lượt chạy: vi phạm khi có ít nhất 2 mức cùng thỏa $Z_l > +2.0$ HOẶC cùng thỏa $Z_l < -2.0$.
- **Test Vector `TV-023`:**
  - `7T`: Chuỗi `[5.01, 5.05, 5.09, 5.14, 5.20, 5.25, 5.31]` → **`7T` = `TRUE` (REJECTION)**; đổi điểm cuối thành `5.25` (bằng điểm trước) → **`7T` = `FALSE`**.
  - `Across-Level`: Lượt chạy có `Mức 1: Z = +2.25`, `Mức 2: Z = -1.85` → `Zmax - Zmin = 4.10 ≥ 4.0` → **`R_4s (ACROSS_LEVEL)` = `TRUE`**; lượt chạy có `Mức 1: Z = +2.15`, `Mức 2: Z = +2.40` → **`2_2s (ACROSS_LEVEL)` = `TRUE`**.

### `CALC-024` — Chọn Bộ Quy tắc Westgard Động theo Six Sigma (`Sigma-Metrics Selection`)
- **Công thức:** Từ giá trị $\sigma = \frac{TEa\% - |\text{Bias}\%|}{CV\%}$ (`CALC-007`):
  - $\sigma \ge 6.0$ → `["1_3s"]`
  - $5.0 \le \sigma < 6.0$ → `["1_3s", "2_2s", "R_4s"]`
  - $4.0 \le \sigma < 5.0$ → `["1_3s", "2_2s", "R_4s", "4_1s"]`
  - $\sigma < 4.0$ → Toàn bộ bộ luật phòng thủ `["1_3s", "2_2s", "R_4s", "4_1s", "10_x", "8_x", "7T"]` + cảnh báo tăng tần suất QC / rà soát phương pháp.
- **Test Vector `TV-024`:** $\sigma = 6.20 \to$ `["1_3s"]`; $\sigma = 5.40 \to$ `["1_3s", "2_2s", "R_4s"]`; $\sigma = 4.30 \to$ `["1_3s", "2_2s", "R_4s", "4_1s"]`; $\sigma = 3.20 \to$ bộ luật phòng thủ đầy đủ + cảnh báo `< 4.0`.

### `CALC-025` — Thuật toán Tabular CUSUM (`k = 0.5`, `h = 2.7`)
- **Công thức:** Với chuỗi điểm chuẩn hóa $Z_i = (x_i - \mu)/\sigma$, khởi tạo $S_0^+ = 0, S_0^- = 0$:
  - $S_i^+ = \max(0,\; S_{i-1}^+ + Z_i - k)$
  - $S_i^- = \max(0,\; S_{i-1}^- - Z_i - k)$
  - Cảnh báo dịch chuyển dương khi $S_i^+ > h$; dịch chuyển âm khi $S_i^- > h$ (tham số mặc định `k = 0.5`, `h = 2.7`, cấu hình được theo Lab).
- **Test Vector `TV-025`:** Chuỗi $Z = [1.0, 1.2, 1.5, 1.3, 1.1]$ với `k = 0.5, h = 2.7`:
  - $i=1: S^+ = 0.50$; $i=2: S^+ = 1.20$; $i=3: S^+ = 2.20$; $i=4: S^+ = 3.00 > 2.70 \to$ **`CUSUM_POS_SHIFT` kích hoạt tại điểm 4** (khi chưa hề vượt `1_2s` hay `10_x`!).

### `CALC-026` — Biểu đồ `Youden Plot` & `OPSpecs Chart`
- **Công thức:**
  - **Youden Plot:** Mỗi lượt chạy có đủ 2 mức `(L1, L2)` tạo 1 điểm tọa độ $(Z_{L1}, Z_{L2})$ trên mặt phẳng 2 chiều kèm hộp chuẩn $[-2, +2]^2$, $[-3, +3]^2$ và đường chéo 45° ($Z_{L1} = Z_{L2}$): điểm phân bố dọc đường 45° phản ánh **sai số hệ thống**, phân bố lệch khỏi đường 45° phản ánh **sai số ngẫu nhiên**.
  - **OPSpecs Chart:** Trục hoành `CV%` (từ `0` đến `TEa% / 2`), trục tung `|Bias%|` (từ `0` đến `TEa%`). Đường giới hạn vận hành tuyến tính cho từng quy tắc/số lặp $N$: $|\text{Bias}\%| \le TEa\% - \Delta SE_{\text{crit}} \cdot CV\%$ (hoặc phương trình đường bao $\text{Bias}\% = TEa\% - m \cdot CV\%$ với $m = z_{\text{crit}} + \Delta SE_{\text{crit}}$ theo bảng OPSpecs chuẩn Westgard).
- **Test Vector `TV-026`:** Với `TEa% = 10%`, `|Bias%| = 1.5%`, `CV% = 1.2%` → điểm vận hành `(1.2, 1.5)` nằm gọn dưới đường 6-Sigma ($\text{Bias} = 10 - 6 \times 1.2 = 2.8\% > 1.5\%$) → vùng **World Class (`Sigma = 7.08`)**, khuyến nghị `1_3s` với `N = 2`.

### `CALC-027` — Ngoại kiểm EQA `ISO 13528`: `Z-score (SDI)` & `%Bias`
- **Công thức:**
  - $Z = \frac{X - \text{Mean}_{\text{target}}}{SD_{\text{target}}}$ (điều kiện $SD_{\text{target}} > 0$)
  - $\%\text{Bias} = \frac{X - \text{Mean}_{\text{target}}}{\text{Mean}_{\text{target}}} \times 100\%$ (điều kiện $\text{Mean}_{\text{target}} \neq 0$)
  - Phân loại theo `ISO 13528`: $|Z| < 2.0 \to$ `PASS` (Đạt); $2.0 \le |Z| < 3.0 \to$ `WARNING` (Cảnh báo); $|Z| \ge 3.0 \to$ `FAIL` (Bác bỏ / Không đạt).
- **Test Vector `TV-027`:** $X = 5.75$, $\text{Mean}_{\text{target}} = 5.50$, $SD_{\text{target}} = 0.10 \to Z = +2.50$ (`WARNING`), $\%\text{Bias} = +4.545455\%$; với $X = 5.85 \to Z = +3.50$ (`FAIL`, tự gợi ý tạo CAPA).

### `CALC-028` — Ngoại kiểm EQA `ISO 13528`: Chỉ số `En` Score
- **Công thức:**
  - $E_n = \frac{X - \text{Mean}_{\text{target}}}{\sqrt{U_{\text{lab}}^2 + U_{\text{ref}}^2}}$ (với $U_{\text{lab}}, U_{\text{ref}} \ge 0$ và $U_{\text{lab}}^2 + U_{\text{ref}}^2 > 0$, cùng hệ số phủ $k = 2$).
  - Kết luận: $|E_n| \le 1.0 \to$ `PASS` (Chấp nhận); $|E_n| > 1.0 \to$ `FAIL` (Không chấp nhận).
- **Test Vector `TV-028`:** $X = 5.80$, $\text{Mean}_{\text{target}} = 5.50$, $U_{\text{lab}} = 0.24$, $U_{\text{ref}} = 0.18 \to \sqrt{0.24^2 + 0.18^2} = 0.30 \to E_n = +1.000000$ (`PASS` tại biên); với $X = 5.81 \to E_n = +1.033333$ (`FAIL`).
