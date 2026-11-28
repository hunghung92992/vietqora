# IQC MVP SPECIFICATION — Đặc tả Yêu cầu (`FR-001`–`015`, `NFR-001`–`010`) & Động cơ Tính toán (`CALC-001`–`008`)

- **Phạm vi:** **MVP 1 — `MOD-003` Internal Quality Control (IQC)** *(ưu tiên sản phẩm đã chốt `DECIDED` tại `Q-001`, `RL-015`)*.
- **Tính chất tài liệu:** **`TO-BE / PROPOSED`** (Thiết kế độc lập theo chiến lược `CLEAN-ROOM INDEPENDENT RECONSTRUCTION`, không phụ thuộc mã nguồn gốc XN360, **chưa phải phê duyệt triển khai mã nguồn `GĐ 6`**).
- **Cơ sở tham chiếu:** Quan sát hộp đen `EV-003`, `EV-011` (`AS-IS`) kết hợp tiêu chuẩn công khai độc lập **`CLSI C24-Ed4`**, **`Westgard Multi-Rules`**, **`Six Sigma Quality Management`** và **`ISO 15189:2022`**.
- **Ràng buộc mở chưa chốt:** Mô hình phân quyền chi tiết (`Q-006`) và yêu cầu chuyển đổi dữ liệu (`Q-008`) vẫn **`OPEN`** — các vai trò `RBAC` dưới đây là **đề xuất thiết kế `TO-BE / PROPOSED`**.

---

## Phần A: Yêu cầu Chức năng (`FR-001`–`FR-015` — `TO-BE / PROPOSED`)

*(Mọi `FR-XXX` áp dụng trên không gian `tenant_id` cô lập; trạng thái phê duyệt hiện tại: `DRAFT` — chờ chốt `Q-006`, `Q-008` và phê duyệt `GĐ 6`.)*

### [FR-001] Quản lý Không gian Lab & Chế độ Demo Cô lập (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-007`), `FEAT-022`, `FEAT-028`, `API-004`, `WF-003`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD`, `SYS_ADMIN` (tạo/sửa/lưu trữ mềm); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Người dùng đã xác thực `OAuth2/OIDC` và thuộc `tenant_id` hợp lệ.
- **Luồng chính:** (1) Xem danh sách Lab thuộc `tenant_id`; (2) Tạo Lab mới với tên duy nhất trong tenant; (3) Chọn Lab hoạt động cho toàn bộ 5 bước IQC; (4) Tùy chọn truy cập `Demo Lab` chỉ đọc có dữ liệu tổng hợp không PII.
- **Luồng thay thế / Ngoại lệ:** Trùng tên Lab → `409 Conflict`; thao tác ghi trên `Demo Lab` → `403 READ_ONLY_DEMO_LAB`; vai trò không đủ quyền → `403`.
- **Quy tắc kiểm tra (Validation):** `name` bắt buộc (`2..120` ký tự), lọc chặn mẫu PII (`BR-002`), không cho xóa cứng Lab đã có dữ liệu chạy QC (chỉ soft-delete).
- **Chuyển trạng thái:** `Created(ACTIVE)` → `Archived(SOFT_DELETED)` ↔ `Restored(ACTIVE)`.
- **Tiêu chí nghiệm thu:** Tạo/chuyển đổi Lab thành công; 100% thao tác ghi vào `Demo Lab` bị chặn; ghi nhận `audit_events`.

### [FR-002] Bước 1 — Quản lý Danh mục Xét nghiệm & Mục tiêu Chất lượng (`TEa`, `Bias`, `CV`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-008`), `FEAT-023`, `API-005`, `ENT-005`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (CRUD mềm); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đã chọn `lab_id` ở trạng thái `ACTIVE` (không phải `Demo Lab`).
- **Luồng chính:** Thêm/sửa/xem danh mục xét nghiệm gồm mã xét nghiệm, tên, đơn vị đo, `TEa %`, `Bias cho phép %`, `CV cho phép %`, nguồn tham khảo mục tiêu chất lượng (CLIA/EFLM/RiliBÄK/nội bộ) và ghi chú.
- **Luồng thay thế / Ngoại lệ:** Nhập `TEa ≤ 0`, `Bias < 0` hoặc `CV ≤ 0` → `422`; trùng `(lab_id, code)` → `409`.
- **Validation:** `tea_pct > 0`, `allowable_cv_pct > 0`, `allowable_bias_pct >= 0`, `unit` bắt buộc (`1..32` ký tự).
- **Chuyển trạng thái:** `Active` → `Inactive` (vẫn giữ tham chiếu lịch sử cho các chuỗi đã chạy).
- **Tiêu chí nghiệm thu:** Lưu và hiển thị đủ 6 cột chuẩn; không cho sửa `unit` gây sai lệch khi đã có phép đo nếu chưa tạo xét nghiệm/chuỗi mới.

### [FR-003] Bước 1 — Quản lý Danh mục Thiết bị & Phương pháp Đo (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-008`), `FEAT-029`, `API-006`, `ENT-005`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (CRUD mềm); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đã chọn `lab_id` hợp lệ.
- **Luồng chính:** Quản lý danh mục `Thiết bị` (mã máy, tên máy, nhà sản xuất, trạng thái hoạt động) và `Phương pháp đo` (tên phương pháp, nguyên lý phân tích) tách biệt để ghép thành chuỗi IQC.
- **Luồng thay thế / Ngoại lệ:** Trùng mã thiết bị trong Lab → `409`; thử xóa thiết bị đang gắn chuỗi có dữ liệu → chặn (`409 IN_USE`), chỉ cho phép chuyển `INACTIVE`.
- **Validation:** Mã & tên thiết bị/phương pháp bắt buộc (`1..120` ký tự), chặn PII.
- **Chuyển trạng thái:** `Active` ↔ `Inactive`.
- **Tiêu chí nghiệm thu:** Danh sách trả về chính xác bộ đếm theo Lab và lọc được ở Bước 2–4.

### [FR-004] Bước 1 — Quản lý Mẫu QC & Lô QC theo Hạn sử dụng (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-008`), `FEAT-029`, `API-006`, `ENT-005`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (CRUD mềm); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đã chọn `lab_id` hợp lệ.
- **Luồng chính:** Tạo `Mẫu QC` (tên vật liệu, hãng sản xuất, số mức QC `1..3`) và tạo các `Lô QC` trực thuộc (mã lô, ngày mở/bắt đầu dùng, ngày hết hạn `expiry_date`).
- **Luồng thay thế / Ngoại lệ:** `expiry_date` đã quá hạn khi nhập kết quả Bước 3 → hiển thị cảnh báo `EXPIRED_LOT_WARNING` (không chặn xem lịch sử); trùng `(qc_material_id, lot_code)` → `409`.
- **Validation:** `levels_count ∈ [1, 3]`, `lot_code` bắt buộc, `expiry_date >= opened_date` (nếu có `opened_date`).
- **Chuyển trạng thái:** `Planned` → `Active` → `Expired` / `Closed`.
- **Tiêu chí nghiệm thu:** Quản lý song song nhiều lô kế tiếp (ví dụ Lô cũ + Lô mới) và hiển thị rõ HSD trên các bộ lọc Bước 2–3.

### [FR-005] Bước 1 — Quản lý Chuỗi Nội kiểm (`IQC Chain`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-008`), `FEAT-029`, `API-007`, `ENT-005`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (tạo/ngưng kích hoạt); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đã tồn tại `Analyte`, `Instrument`, `Method` và `QcMaterial` thuộc cùng `lab_id`.
- **Luồng chính:** Ghép 4 thành phần `(Analyte × Instrument × Method × QcMaterial)` thành một `Chuỗi IQC` duy nhất kèm màu hiển thị biểu đồ.
- **Luồng thay thế / Ngoại lệ:** Tổ hợp 4 khóa đã tồn tại trong Lab → `409 DUPLICATE_CHAIN`; thành phần thuộc Lab/tenant khác → `403`/`404`.
- **Validation:** Bắt buộc đủ 4 khóa ngoại cùng `tenant_id` & `lab_id`.
- **Chuyển trạng thái:** `Active` ↔ `Archived`.
- **Tiêu chí nghiệm thu:** Mỗi chuỗi hiển thị nhất quán từ Bước 2 đến Bước 5 kèm đúng đơn vị của `Analyte`.

### [FR-006] Bước 2 — Thiết lập & Phiên bản hóa Khoảng Kiểm soát theo Lô (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-009`), `FEAT-024`, `FEAT-030`, `API-008`, `BR-008`, `CALC-001`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (tạo phiên bản mới); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Chuỗi và Lô QC đang tồn tại và hợp lệ.
- **Luồng chính:** Lọc theo `Mẫu QC`, `Lô`, `Thiết bị`; tạo phiên bản `ControlLimit` mới cho `(chain_id, lot_id, level_no)` gồm `TV` (tùy chọn), `NSX TB/khoảng` (tùy chọn), `TB (mean)`, `SD`, `effective_from` và cờ `is_new_lot`; hệ thống tự tính `CV%` và `TB ± 2 SD` (`CALC-001`).
- **Luồng thay thế / Ngoại lệ:** `SD <= 0` → `422`; `effective_from` trùng ngày phiên bản đang có → yêu cầu tạo bản điều chỉnh có lý do (lưu vết `SUPERSEDED`, không ghi đè mất lịch sử); sửa khoảng mới không làm thay đổi hồi tố `SDI` của ngày chạy trước `effective_from`.
- **Validation:** `sd > 0`, `mean` số hữu hạn, `level_no ∈ [1, levels_count]`, `effective_from` định dạng ngày ISO `YYYY-MM-DD`.
- **Chuyển trạng thái:** `Draft` → `Effective` → `Superseded` (khi có phiên bản mới có `effective_from` sau đó).
- **Tiêu chí nghiệm thu:** Bảng 9 cột hiển thị đúng khoảng áp dụng theo ngày hiện tại; thay đổi giới hạn mới bảo toàn nguyên vẹn `SDI` lịch sử.

### [FR-007] Bước 3 — Nhập Kết quả Chạy QC Hằng ngày & Đánh giá Westgard Tức thời (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-010`), `FEAT-025`, `API-009`, `BR-009`, `CALC-002`, `CALC-003`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (nhập/lưu); `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đã chọn `Ngày chạy`, `Lần chạy` (`1..N`), `Lô QC` và tồn tại `ControlLimit` hiệu lực cho ngày chạy đó.
- **Luồng chính:** (1) Lọc theo ngày/lần chạy/thiết bị/mẫu QC/lô; (2) Nhập giá trị đo cho từng mức (`Mức 1..3`) của các chuỗi; (3) Lưu phiên chạy; (4) Hệ thống tính tức thời `SDI` (`CALC-002`), chạy bộ đa quy tắc `Westgard` (`CALC-003`) và trả nhãn cảnh báo/từ chối ngay trên dòng nhập.
- **Luồng thay thế / Ngoại lệ:** Chưa có `ControlLimit` hiệu lực tại `run_date` → `422 MISSING_CONTROL_LIMIT`; giá trị rỗng/không phải số → `422`; nếu có bất kỳ lỗi từ chối đỏ (`1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`), hiển thị biểu ngữ bắt buộc hướng dẫn dừng trả kết quả bệnh nhân (`BR-009`).
- **Validation:** `value` là số thực hữu hạn (chấp nhận cả dấu `.` và `,` theo locale ở UI nhưng chuẩn hóa số thực tại API), `run_index >= 1`, không chứa PII.
- **Chuyển trạng thái:** `PendingEntry` → `Evaluated(PASS | WARNING_1_2S | REJECTED_WESTGARD)`.
- **Tiêu chí nghiệm thu:** Lưu phiên chạy nguyên tử (atomic), trả về `SDI` và danh sách vi phạm đúng từng điểm theo `CALC-002` & `CALC-003`.

### [FR-008] Bước 3 — Hủy / Sửa Lỗi Nhập Liệu có Kiểm toán (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-010`), `API-009`, `API-012`, `ENT-007`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF` (sửa điểm do mình nhập trong cửa sổ thời gian cho phép), `LAB_LEAD` (sửa/đánh dấu loại trừ kèm lý do).
- **Điều kiện tiên quyết:** Điểm đo đã lưu tồn tại trong `tenant_id`.
- **Luồng chính:** Khi phát hiện nhập nhầm giá trị, người dùng gửi chỉnh sửa kèm `reason` bắt buộc; hệ thống cập nhật giá trị mới, tính lại `SDI`/Westgard cho chuỗi bị ảnh hưởng và lưu giá trị cũ/mới vào `audit_events`.
- **Luồng thay thế / Ngoại lệ:** Thiếu `reason` → `422`; không cho phép xóa cứng điểm đo đã từng phát sinh vi phạm Westgard.
- **Validation:** `reason` bắt buộc (`5..500` ký tự), chặn PII.
- **Chuyển trạng thái:** `Recorded` → `Amended(Audited)`.
- **Tiêu chí nghiệm thu:** 100% sửa đổi giá trị đo có bản ghi `before/after` trong `audit_events` và tự động cập nhật lại chuỗi Westgard liên quan.

### [FR-009] Bước 4 — Biểu đồ SDI / Levey-Jennings Đa Chuỗi & Bộ lọc (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-011`), `FEAT-026`, `API-010`, `UI-025`, `UI-026`, `CALC-002`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đã chọn `analyte_id` trong Lab.
- **Luồng chính:** Hiển thị sidebar xét nghiệm kèm huy hiệu tổng số vi phạm; lọc theo `Thời gian` (`1/3/6/12 tháng`, `Tự chọn`), chọn nhiều `Chuỗi` (phân màu riêng), chọn `Mức QC` (phân hình dạng `●`/`■`/`▲`); dựng biểu đồ `Apache ECharts` trục tung `-4..+4 SD` (đường `0`, `±1`, `±2`, `±3`, `±4`), vạch đứng đỏ đánh dấu đổi lô và hiển thị khác biệt cho điểm vi phạm/cảnh báo/loại khỏi thống kê.
- **Luồng thay thế / Ngoại lệ:** Điểm có `|SDI| > 4` được kẹp trực quan tại biên `±4 SD` kèm mũi tên vượt biên và hiển thị giá trị `SDI` thật trong tooltip (`CALC-002`); không có điểm trong kỳ lọc → hiển thị trạng thái rỗng rõ ràng.
- **Validation:** `from <= to`, khoảng lọc tùy chọn tối đa `36 tháng` mỗi truy vấn.
- **Chuyển trạng thái:** `Default(3Months)` ↔ `Filtered(Time/Chain/Level)`.
- **Tiêu chí nghiệm thu:** Khớp 100% số điểm, tọa độ `SDI` và vị trí vạch đổi lô giữa JSON `API-010` và đồ thị `Apache ECharts`.

### [FR-010] Bước 4 — Bảng Kết quả Vi phạm Quy tắc Westgard & Bật/Tắt Cảnh báo `1_2s` (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-011`), `FEAT-026`, `FEAT-031`, `API-011`, `BR-010`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Đang ở Bước 4 của một `analyte_id`.
- **Luồng chính:** Hiển thị thống kê tổng số lần chạy có vi phạm và bảng 8 cột (`Ngày`, `Lần`, `Chuỗi`, `Mức`, `Kết quả`, `SDI`, `Quy tắc`, `Ghi chú khắc phục · Thống kê`); mặc định chỉ hiện lỗi từ chối đỏ (`1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`), cung cấp hộp kiểm `Hiện cả cảnh báo 1_2s`.
- **Luồng thay thế / Ngoại lệ:** Không có vi phạm trong kỳ → hiển thị trạng thái đạt sạch (`0 vi phạm`).
- **Validation:** Tham số `include_1_2s_warning` kiểu boolean (mặc định `false`).
- **Chuyển trạng thái:** `RejectionsOnly` ↔ `WithWarnings_1_2s`.
- **Tiêu chí nghiệm thu:** Bật/tắt hộp kiểm lọc đúng tập bản ghi `1_2s` mà không làm thay đổi dữ liệu gốc.

### [FR-011] Bước 4 — Ghi nhận Hành động Khắc phục & Đánh dấu Loại khỏi Thống kê (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-011`), `FEAT-031`, `API-012`, `ENT-007`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (tạo/cập nhật); `QA_REVIEWER` (xem/duyệt nhận xét).
- **Điều kiện tiên quyết:** Người dùng chọn một điểm trên biểu đồ SDI hoặc một dòng trong bảng vi phạm.
- **Luồng chính:** Mở hộp thoại chi tiết điểm đo → nhập nguyên nhân gốc (`root_cause`), hành động khắc phục (`action_taken`), tùy chọn bật `exclude_from_stats` (loại khỏi thống kê Bước 5 & quy tắc chuỗi liên tiếp) kèm lý do bắt buộc → lưu và tính lại chuỗi thống kê.
- **Luồng thay thế / Ngoại lệ:** Bật `exclude_from_stats = true` nhưng để trống `reason` → `422`; điểm bị loại vẫn hiển thị mờ/gạch trên biểu đồ để bảo toàn vết kiểm toán (không xóa ẩn).
- **Validation:** `action_taken` hoặc `reason` bắt buộc (`5..1000` ký tự), lọc chặn PII.
- **Chuyển trạng thái:** `OpenViolation` → `CorrectiveActionLogged` (tùy chọn `ExcludedFromStats`).
- **Tiêu chí nghiệm thu:** Điểm loại trừ không tham gia tính `TB/SD/CV/Sigma` ở Bước 5 nhưng vẫn còn nguyên trong lịch sử và `audit_events`.

### [FR-012] Bước 5 — Tổng hợp Thống kê Kỳ Dài hạn & Six Sigma (`CLSI C24`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003` (`SUB-012`), `FEAT-027`, `FEAT-032`, `API-013`, `CALC-004`–`CALC-008`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER` (chạy tính & xem).
- **Điều kiện tiên quyết:** Đã chọn khoảng thời gian (1 trong 24 tháng gần nhất hoặc `Tự chọn`) và bấm `Tính`.
- **Luồng chính:** Thu thập các điểm đo hợp lệ (`exclude_from_stats = false`) trong kỳ theo từng `(chain, level)` → tính `N`, `TB`, `SD`, `CV%` (`CALC-004`), `Bias%` (`CALC-005`), `TE%` (`CALC-006`), `Sigma` (`CALC-007`) → đối chiếu `TEa%`/`Bias%`/`CV%` (Bước 1) → xuất gợi ý quy tắc Westgard & tần suất QC theo Sigma (`CALC-008`).
- **Luồng thay thế / Ngoại lệ:** `N < 20` → vẫn tính nhưng gắn cảnh báo `LOW_SAMPLE_SIZE_C24`; thiếu `TV` để tính `Bias%` → trả `bias_pct = null`, `sigma = null` kèm mã lý do `MISSING_TARGET_VALUE`; `CV% = 0` → trả `sigma = null` kèm mã `ZERO_CV`.
- **Validation:** `from <= to`, `z_factor ∈ {1.65, 1.96}` (mặc định `1.65`).
- **Chuyển trạng thái:** `Idle` → `Computing` → `SummaryRendered` (tùy chọn lưu `iqc_sigma_snapshots`).
- **Tiêu chí nghiệm thu:** Tất cả chỉ số khớp tuyệt đối bộ test vector chuẩn trong Phần D (`CALC-004`–`CALC-008`).

### [FR-013] Cấu hình Phạm vi Đánh giá Quy tắc Westgard & Mốc Đổi Lô (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003`, `ALG-005`, `CALC-003`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (cấu hình cấp Lab); `LAB_STAFF`, `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Lab đã được tạo.
- **Luồng chính:** Cho phép cấu hình tường minh cấp Lab cho 2 hành vi vốn là `UNKNOWN` trên XN360: (1) chế độ `within_level_only` vs `cross_level` cho `2_2s`/`4_1s`/`10_x`; (2) `reset_run_sequence_on_lot_change` (mặc định `true`).
- **Luồng thay thế / Ngoại lệ:** Thay đổi cấu hình chỉ áp dụng cho phiên tính từ thời điểm hiệu lực hoặc yêu cầu xác nhận khi tính lại lịch sử.
- **Validation:** Giá trị enum hợp lệ, bắt buộc ghi `audit_events`.
- **Chuyển trạng thái:** `DefaultConfig` → `UpdatedConfig(Versioned)`.
- **Tiêu chí nghiệm thu:** Kết quả kiểm thử thay đổi dự đoán được theo cấu hình và hiển thị rõ chính sách đang áp dụng trên báo cáo Bước 4–5.

### [FR-014] Xuất Báo cáo Nội kiểm Định kỳ & Tải Mẫu Tham khảo TEa (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003`, `FEAT-029`, `API-013`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER`.
- **Điều kiện tiên quyết:** Có dữ liệu tổng hợp kỳ hoặc biểu đồ Bước 4–5.
- **Luồng chính:** Xuất báo cáo nội kiểm định kỳ dạng `PDF`/`CSV` (gồm metadata Lab, khoảng thời gian, biểu đồ SDI, bảng vi phạm + hành động khắc phục, bảng Sigma) và cung cấp mẫu bảng tham khảo `TEa` nguồn công khai (CLIA/EFLM có ghi rõ nguồn gốc).
- **Luồng thay thế / Ngoại lệ:** Không có dữ liệu trong kỳ → `422 NO_DATA_TO_EXPORT`.
- **Validation:** Số liệu xuất ra dùng cùng bộ định dạng `ROUND_HALF_UP` với API/UI.
- **Chuyển trạng thái:** `Requested` → `Generated` → `Downloaded`.
- **Tiêu chí nghiệm thu:** Số liệu trong `PDF`/`CSV` trùng khớp 100% với JSON API (`TC-017`).

### [FR-015] Sổ Kiểm toán Bất biến & Bộ lọc Chặn PII trên Toàn bộ IQC (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-003`, `BR-002`, `API-003`, `ENT-001`
- **Tác nhân & Quyền đề xuất:** Tự động áp dụng mọi vai trò; `LAB_LEAD`, `QA_REVIEWER`, `SYS_ADMIN` xem sổ kiểm toán.
- **Điều kiện tiên quyết:** Mọi yêu cầu ghi (`POST`/`PUT`/`PATCH`/`DELETE`) vào `/api/v1/iqc/*`.
- **Luồng chính:** (1) Middleware quét mọi trường văn bản tự do (`notes`, `root_cause`, `action_taken`, `name`) để chặn chuỗi khớp mẫu CCCD 12 số, SĐT, email cá nhân; (2) Ghi bản ghi `audit_events` không thể sửa/xóa cho mọi thay đổi trạng thái.
- **Luồng thay thế / Ngoại lệ:** Phát hiện mẫu PII → từ chối `422 PII_PATTERN_BLOCKED` và không ghi giá trị thô vào log.
- **Validation:** Mẫu regex PII có cấu hình và bộ test dương tính/âm tính giả (không chặn nhầm mã lô hoặc số đo khoa học).
- **Chuyển trạng thái:** `RequestReceived` → `PiiChecked` → `Committed + Audited` | `Rejected(422)`.
- **Tiêu chí nghiệm thu:** 100% payload chứa mẫu PII tổng hợp bị từ chối `422` và không tồn tại trong DB hay log ứng dụng (`TC-023`, `TC-024`).

---

## Phần B: Yêu cầu Phi Chức năng (`NFR-001`–`NFR-010` — `TO-BE / PROPOSED`)

| Mã (`NFR`) | Nhóm chất lượng | Đặc tả Yêu cầu (`TO-BE / PROPOSED`) | Tiêu chí Nghiệm thu Kiểm thử được (Testable Acceptance Criteria) | Truy vết `TC-XXX` |
| --- | --- | --- | --- | --- |
| `NFR-001` | Bảo mật & Cô lập Tenant | Mọi bản ghi IQC gắn bắt buộc `tenant_id`; mọi truy vấn CSDL lọc cứng theo `tenant_id` (kết hợp PostgreSQL RLS); xác thực `OAuth2/OIDC`, phân quyền `RBAC` trên từng endpoint | `100%` test truy cập chéo tenant (`Tenant A → Tenant B`) trả `403`/`404`; `0` rò rỉ dữ liệu trong `TC-021`, `TC-022` | `TC-021`, `TC-022`, `TC-041` |
| `NFR-002` | Chống PII & Vệ sinh Log | Không thiết kế cột PII bệnh nhân; middleware chặn mẫu PII ở trường tự do; tuyệt đối không ghi JWT, cookie, mật khẩu hay PII vào log ứng dụng | `100%` payload chứa mẫu CCCD/SĐT/email tổng hợp bị chặn `422`; quét log CI trả `0` bí mật/PII | `TC-023`, `TC-024`, `TC-042` |
| `NFR-003` | Khả năng Kiểm toán (`Auditability`) | Bảng `audit_events` áp dụng quyền chỉ chèn (`INSERT`-only đối với role ứng dụng, thu hồi `UPDATE`/`DELETE`); lưu `actor_id`, `tenant_id`, `entity_type`, `entity_id`, `action`, `before_json`, `after_json`, `reason`, `created_at_utc` | Thử `UPDATE`/`DELETE` trên `audit_events` bằng role ứng dụng bị CSDL từ chối; `100%` thao tác ghi IQC có đúng 1 bản ghi kiểm toán | `TC-024`, `TC-043` |
| `NFR-004` | Hiệu năng Truy vấn & Tính toán | API nhập kết quả & đánh giá Westgard (`API-009`): `p95 < 200 ms`; API chuỗi biểu đồ `2.000` điểm (`API-010`): `p95 < 500 ms`; API tổng hợp Sigma 24 tháng (`API-013`): `p95 < 300 ms` | Benchmark tự động trên container `Docker` cô lập đạt đủ 3 ngưỡng `p95` với bộ seed `2.000` điểm | `TC-020` |
| `NFR-005` | Độ tin cậy & Toàn vẹn Giao dịch | Mọi thao tác lưu phiên chạy QC, cập nhật `ControlLimit` và ghi `audit_events` thực hiện trong cùng giao dịch ACID của `PostgreSQL`; không bao giờ để lệch số liệu giữa điểm đo và bảng vi phạm | Kiểm thử ép lỗi giữa giao dịch (fault injection) xác nhận rollback sạch `100%`, `0` bản ghi mồ côi | `TC-014`, `TC-043` |
| `NFR-006` | Sao lưu & Khôi phục 5 Chiều | Hỗ trợ sao lưu tự động hằng ngày + WAL `PITR` `PostgreSQL` (`RPO ≤ 15 phút`, `RTO ≤ 2 giờ` đề xuất), soft-delete phục vụ khôi phục từng bản ghi, và diễn tập restore drill định kỳ đáp ứng đủ 5 chiều `BACKUP_RESTORE_ASSESSMENT.md` | Diễn tập `TC-016` trên Staging cô lập đạt `5/5` chiều (Granular, Referential Integrity, Attachments, Audit History, Delta Data) | `TC-015`, `TC-016`, `TC-044` |
| `NFR-007` | Độ chính xác Số học & Tính tái lập | Mọi phép tính trong `calc-engine` (`NumPy/SciPy`) dùng `IEEE 754 float64`, thuần hàm (deterministic), chỉ làm tròn `ROUND_HALF_UP` tại tầng trình bày và gắn `engine_version` vào snapshot kết quả | Chạy lặp `100` lần cùng đầu vào cho kết quả giống hệt nhau; sai số so với test vector chuẩn `≤ 1e-6` | `TC-012`, `TC-013`, `TC-025`–`TC-034` |
| `NFR-008` | Khả năng Bảo trì & Tách biệt Kiến trúc | Tách độc lập `calc-engine` (thuần Python/NumPy/SciPy, không import FastAPI/SQLAlchemy), độ phủ unit test `calc-engine ≥ 95%`, toàn bộ schema quản lý bằng migration Alembic có kiểm tra nâng/hạ phiên bản | Pipeline `GitHub Actions` chạy `Pytest --cov` đạt `≥ 95%` cho `calc-engine` và `alembic upgrade/downgrade` pass | `TC-025`–`TC-044` |
| `NFR-009` | Khả năng Truy cập (`Accessibility`) | Giao diện tuân thủ `WCAG 2.1 AA`: điều hướng bằng bàn phím đầy đủ trên bảng nhập Bước 3, độ tương phản màu đạt `≥ 4.5:1`, không chỉ dùng màu sắc để phân biệt lỗi (phải kèm nhãn chữ `1_3s`/`1_2s` và hình dạng điểm `●`/`■`), vùng `aria-live="polite"` cho cảnh báo vi phạm | Kiểm tra `Playwright` + `axe-core` trên 5 màn hình IQC trả `0` lỗi mức Critical/Serious | `TC-001` |
| `NFR-010` | Khả năng Sử dụng & Đa thiết bị | Hiển thị chuẩn trên Desktop (`≥1280px`), Tablet (`768px`) và Mobile (`390px`); hỗ trợ nhập nhanh bằng phím `Enter`/`Tab`, nhận diện dấu phẩy hoặc chấm thập phân theo chuẩn tiếng Việt và thông báo lỗi định hướng hành động rõ ràng | E2E `Playwright` qua 3 viewport đạt `0` lỗi tràn ngang và hoàn thành luồng nhập Bước 3 bằng bàn phím | `TC-001`, `TC-007` |

---

## Phần D: Đặc tả Động cơ Tính toán IQC (`CALC-001`–`CALC-008` — `TO-BE / PROPOSED`)

> **Tuyên bố nguồn công thức:** Toàn bộ công thức dưới đây xuất phát từ **tiêu chuẩn công khai quốc tế (`CLSI C24-Ed4`, `Westgard QC`)**, **KHÔNG khẳng định cài đặt nội bộ phía máy chủ của XN360 giống hệt** các lựa chọn cấu hình mặc định `TO-BE`.

### [CALC-001] Giới hạn Khoảng Kiểm soát & Hệ số Biến thiên Cơ sở (`TB ± 2 SD`, `CV%`)
- **Liên kết:** `FR-006`, `BR-008`
- **Inputs:** `mean` ($\bar{x}$, số thực), `sd` ($s$, số thực dương).
- **Outputs:** `cv_pct`, `lower_1sd`, `upper_1sd`, `lower_2sd`, `upper_2sd`, `lower_3sd`, `upper_3sd`.
- **Units & Precision:** `mean`, `sd`, `±k SD` theo đơn vị của `Analyte`; `cv_pct` theo `%`. Tính `float64`, hiển thị `2` chữ số thập phân (hoặc theo cấu hình xét nghiệm).
- **Formula Source:** Quy ước biểu đồ kiểm soát Levey-Jennings / `CLSI C24-Ed4`:
  - $\text{CV\%} = \frac{s}{|\bar{x}|} \times 100$ (khi $\bar{x} \neq 0$)
  - $\text{Limit}_{\pm k\text{SD}} = \bar{x} \pm k \cdot s \quad (k \in \{1, 2, 3\})$
- **Thresholds:** Hiển thị chính ở Bước 2 là `TB ± 2 SD`; đồ thị Bước 4 hiển thị các mốc `±1`, `±2`, `±3`, `±4 SD`.
- **Rounding:** Tính nguyên `float64`; hiển thị `ROUND_HALF_UP` (mặc định `2` chữ số thập phân).
- **Error Conditions:** `sd <= 0` → `422 INVALID_SD`; `mean` hoặc `sd` là `NaN`/`Inf` → `422`.
- **Boundary Cases:** `mean == 0` → `cv_pct = null` kèm cờ `ZERO_MEAN_CV_UNDEFINED`; `lower_2sd < 0` cho đại lượng không âm vẫn giữ nguyên giá trị toán học và gắn chú thích nếu cần.
- **Test Vector:** `mean = 5.50`, `sd = 0.11` → `cv_pct = 2.00%`, `lower_2sd = 5.28`, `upper_2sd = 5.72`.
- **Known vs Unknown (`AS-IS`):** Đã quan sát hiển thị `TB ± 2 SD` và `CV %` trên Bước 2 `EV-003`; hành vi XN360 khi `mean = 0` là `UNKNOWN`.

### [CALC-002] Chỉ số Độ lệch Chuẩn (`SDI` / Z-Score)
- **Liên kết:** `FR-007`, `FR-009`, `ALG-004`
- **Inputs:** `x` (giá trị đo QC), `mean` ($\bar{x}$) và `sd` ($s$) của phiên bản `ControlLimit` hiệu lực tại `run_date` cho `(chain_id, lot_id, level_no)`.
- **Outputs:** `sdi` (số thực có dấu `±`), `plot_sdi` (giá trị hiển thị trên trục `-4..+4`), `is_clamped` (boolean).
- **Units & Precision:** Không đơn vị (`SD`); tính `float64`, hiển thị `2` chữ số thập phân kèm dấu (`+1.08`, `-2.68`).
- **Formula Source:** `CLSI C24-Ed4` & công thức quan sát trực tiếp tại `EV-003`:
  - $\text{SDI} = \frac{x - \bar{x}}{s}$
  - $\text{plot\_sdi} = \max(-4.0,\ \min(4.0,\ \text{SDI}))$
- **Thresholds:** `|SDI| > 2.0` (vùng cảnh báo), `|SDI| > 3.0` (vùng từ chối `1_3s`), `|SDI| > 4.0` (kẹp trực quan ở biên đồ thị).
- **Rounding:** Đánh giá Westgard thực hiện trên `sdi` `float64` chưa làm tròn; hiển thị `ROUND_HALF_UP(2)`.
- **Error Conditions:** Không tìm thấy `ControlLimit` hiệu lực → `422 MISSING_CONTROL_LIMIT`; `sd <= 0` → `422 INVALID_SD`.
- **Boundary Cases:** `x == mean` → `sdi = 0.00`; `|SDI| == 2.000000` (chính xác bằng `2.0`) không kích hoạt `1_2s` (dùng bất đẳng thức nghiêm ngặt `> 2.0`); `SDI = +4.50` → `plot_sdi = +4.00`, `is_clamped = true`.
- **Test Vector:** `x = 5.2052`, `mean = 5.50`, `sd = 0.11` → `sdi = -2.680000` (hiển thị `-2.68`), `is_clamped = false`.
- **Known vs Unknown (`AS-IS`):** Công thức `SDI = (x − TB)/SD` đã `OBSERVED` tại `EV-003`; việc XN360 so sánh `> 2` trên số trước hay sau làm tròn là `UNKNOWN`.

### [CALC-003] Động cơ Đánh giá Đa Quy tắc `Westgard` (`1_2s`, `1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`)
- **Liên kết:** `FR-007`, `FR-010`, `FR-013`, `BR-010`, `ALG-005`
- **Inputs:** Chuỗi có thứ tự thời gian `(run_date, run_index)` các điểm đo hợp lệ (`exclude_from_stats = false`) của một `chain_id`, kèm `level_no`, `lot_id`, `sdi`, và cấu hình Lab (`scope_mode`: `WITHIN_AND_CROSS_LEVEL` mặc định vs `WITHIN_LEVEL_ONLY`; `reset_on_lot_change`: `true` mặc định).
- **Outputs:** Danh sách mã quy tắc vi phạm trên điểm hiện tại: `warnings[]` (`1_2s`), `rejections[]` (`1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`), `stop_release_required` (`len(rejections) > 0`).
- **Units & Precision:** So sánh trực tiếp trên `sdi` (`float64`).
- **Formula Source:** **Westgard Multi-Rules (`westgard.com` / `CLSI C24-Ed4`)**:
  - **`1_2s` (Cảnh báo):** $|z_i| > 2$
  - **`1_3s` (Từ chối — sai số ngẫu nhiên):** $|z_i| > 3$
  - **`2_2s` (Từ chối — sai số hệ thống):** 2 điểm liên tiếp cùng phía vượt `2 SD`: $(z_i > 2 \land z_{i-1} > 2)$ hoặc $(z_i < -2 \land z_{i-1} < -2)$ (xét nội-mức và/hoặc giữa 2 mức trong cùng phiên chạy theo `scope_mode`)
  - **`R_4s` (Từ chối — sai số ngẫu nhiên, đa mức trong cùng phiên chạy):** Trong cùng `(chain_id, run_date, run_index)` có 2 mức khác nhau thỏa mãn $(z_a > 2 \land z_b < -2 \land |z_a - z_b| > 4)$
  - **`4_1s` (Từ chối — sai số hệ thống):** 4 điểm liên tiếp cùng phía vượt `1 SD`: $\forall j \in \{0..3\},\ z_{i-j} > 1$ hoặc $\forall j \in \{0..3\},\ z_{i-j} < -1$
  - **`10_x` (Từ chối — sai số hệ thống):** 10 điểm liên tiếp nằm cùng một phía đường trung bình: $\forall j \in \{0..9\},\ z_{i-j} > 0$ hoặc $\forall j \in \{0..9\},\ z_{i-j} < 0$
- **Thresholds:** Strict inequality (`> 0`, `> 1`, `> 2`, `> 3`, `> 4`).
- **Rounding:** Không làm tròn trước khi so sánh ngưỡng.
- **Error Conditions:** Chuỗi đầu vào rỗng → trả danh sách rỗng; thiếu cặp mức ở cùng phiên chạy → bỏ qua `R_4s` (không phát lỗi).
- **Boundary Cases:** (1) Điểm gắn `exclude_from_stats = true` bị bỏ qua khỏi cửa sổ liên tiếp; (2) Đổi `lot_id` sẽ ngắt cửa sổ `2_2s`, `4_1s`, `10_x` khi `reset_on_lot_change = true`; (3) `z_i = 0.0` ngắt chuỗi `10_x`; (4) Một điểm có thể đồng thời kích hoạt nhiều quy tắc (ví dụ `1_3s` + `2_2s` + `4_1s`).
- **Test Vectors:**
  - `V1 (1_3s)`: `[+3.12]` → `warnings=['1_2s']`, `rejections=['1_3s']`, `stop_release=true`.
  - `V2 (R_4s)`: Cùng phiên `Mức 1 = +2.20`, `Mức 2 = -2.10` (`|Δ| = 4.30 > 4`) → `rejections=['R_4s']`.
  - `V3 (4_1s)`: `[+1.10, +1.25, +1.05, +1.40]` → điểm thứ 4 kích hoạt `rejections=['4_1s']`.
  - `V4 (10_x)`: 10 điểm liên tiếp `+0.10 .. +0.90` cùng lô → điểm thứ 10 kích hoạt `rejections=['10_x']`; nếu đổi lô ở điểm thứ 6 với `reset_on_lot_change=true` → không kích hoạt `10_x`.
- **Known vs Unknown (`AS-IS`):** 6 mã quy tắc và phân mức cảnh báo/từ chối đã `OBSERVED` tại `EV-003`; chính sách mặc định của XN360 về `cross_level` và `reset_on_lot_change` là `UNKNOWN` → thiết kế `TO-BE` cho cấu hình tường minh (`FR-013`).

### [CALC-004] Thống kê Mô tả Kỳ Dài hạn (`N`, `TB`, `SD`, `CV%`)
- **Liên kết:** `FR-012`, `ALG-006`
- **Inputs:** Tập $X = \{x_1, \dots, x_N\}$ các điểm đo hợp lệ (`exclude_from_stats = false`) trong khoảng `[from, to]` cho mỗi `(chain_id, level_no)` (tách theo lô hoặc gộp chuẩn hóa theo thiết kế kỳ).
- **Outputs:** `n`, `mean_obs`, `sd_obs`, `cv_obs_pct`, `low_n_warning` (`n < 20`).
- **Units & Precision:** `mean_obs`, `sd_obs` theo đơn vị `Analyte`; `cv_obs_pct` theo `%`; tính `float64`, hiển thị `2` chữ số thập phân.
- **Formula Source:** Thống kê mẫu không chệch (`CLSI C24-Ed4`, `ddof = 1` trong `NumPy`):
  - $\bar{x}_{\text{obs}} = \frac{1}{N}\sum_{i=1}^{N} x_i$, $\quad s_{\text{obs}} = \sqrt{\frac{1}{N-1}\sum_{i=1}^{N}(x_i - \bar{x}_{\text{obs}})^2}$, $\quad \text{CV\%}_{\text{obs}} = \frac{s_{\text{obs}}}{|\bar{x}_{\text{obs}}|} \times 100$
- **Thresholds:** Khuyến nghị `CLSI C24` tối thiểu `N >= 20` điểm (gắn cảnh báo khi `2 <= N < 20`).
- **Rounding:** `ROUND_HALF_UP(2)` khi hiển thị.
- **Error Conditions:** `N < 2` → `sd_obs = null`, `cv_obs_pct = null` kèm mã `INSUFFICIENT_DATA_N_LT_2`.
- **Boundary Cases:** Mọi $x_i$ bằng nhau → `sd_obs = 0.0`, `cv_obs_pct = 0.0`; `mean_obs = 0` → `cv_obs_pct = null`.
- **Test Vector:** `X = [5.40, 5.50, 5.60, 5.50, 5.50]` (`N = 5`) → `mean_obs = 5.50`, `sd_obs = 0.070711` (hiển thị `0.07`), `cv_obs_pct = 1.285649%` (hiển thị `1.29%`), `low_n_warning = true`.
- **Known vs Unknown (`AS-IS`):** Tên chỉ số `TB, SD, CV` quan sát ở mô tả Bước 5 `EV-003`; hành vi gộp nhiều lô trên XN360 là `UNKNOWN`.

### [CALC-005] Độ chệch Quan sát (`Bias` & `Bias%`)
- **Liên kết:** `FR-012`, `ALG-006`
- **Inputs:** `mean_obs` (từ `CALC-004`), `target_value` (`TV` từ `ControlLimit` hoặc giá trị nhóm đồng đẳng/ngoại kiểm).
- **Outputs:** `bias_abs`, `bias_pct`.
- **Units & Precision:** `bias_abs` theo đơn vị `Analyte`; `bias_pct` theo `%`; tính `float64`, hiển thị `2` chữ số thập phân.
- **Formula Source:** `CLSI C24-Ed4` / `Westgard QC`:
  - $\text{Bias} = \bar{x}_{\text{obs}} - \text{TV}$, $\quad \text{Bias\%} = \frac{\bar{x}_{\text{obs}} - \text{TV}}{\text{TV}} \times 100$
- **Thresholds:** Đối chiếu `|Bias%| <= allowable_bias_pct` (Bước 1).
- **Rounding:** `ROUND_HALF_UP(2)` khi hiển thị.
- **Error Conditions:** `TV` trống (`null`) → trả `null` kèm mã `MISSING_TARGET_VALUE`; `TV == 0` → `bias_pct = null` kèm mã `ZERO_TARGET_VALUE`.
- **Boundary Cases:** `mean_obs == TV` → `bias_abs = 0.00`, `bias_pct = 0.00%`; `bias` âm giữ nguyên dấu `-` ở hiển thị và lấy trị tuyệt đối `|Bias%|` khi tính `TE%`/`Sigma`.
- **Test Vector:** `mean_obs = 5.61`, `TV = 5.50` → `bias_abs = +0.11`, `bias_pct = +2.00%`.
- **Known vs Unknown (`AS-IS`):** Chưa quan sát đầu ra thực tế của nút `Tính` Bước 5 trên XN360 (`UNKNOWN`).

### [CALC-006] Sai số Toàn phần Quan sát (`TE%`)
- **Liên kết:** `FR-012`, `ALG-006`
- **Inputs:** `bias_pct` (từ `CALC-005`), `cv_obs_pct` (từ `CALC-004`), `z_factor` (mặc định `1.65` cho mức tin cậy 1 phía 95%; tùy chọn `1.96`).
- **Outputs:** `te_pct`, `meets_tea` (`te_pct <= tea_pct`).
- **Units & Precision:** `%`; tính `float64`, hiển thị `2` chữ số thập phân.
- **Formula Source:** Mô hình sai số toàn phần Westgard (`TE = |Bias| + z × CV`):
  - $\text{TE\%} = |\text{Bias\%}| + z \times \text{CV\%}_{\text{obs}}$
- **Thresholds:** Đạt yêu cầu chất lượng khi `te_pct <= tea_pct` (Bước 1).
- **Rounding:** `ROUND_HALF_UP(2)` khi hiển thị.
- **Error Conditions:** Thiếu `bias_pct` hoặc `cv_obs_pct` → `te_pct = null`.
- **Boundary Cases:** `bias_pct = 0` → `te_pct = z * cv_obs_pct`; `te_pct == tea_pct` → `meets_tea = true`.
- **Test Vector:** `|Bias%| = 2.00%`, `CV% = 1.50%`, `z = 1.65`, `TEa% = 8.00%` → `TE% = 4.475%` (hiển thị `4.48%`), `meets_tea = true`.
- **Known vs Unknown (`AS-IS`):** Hệ số `z` mặc định trên XN360 là `UNKNOWN` (`TO-BE` hiển thị công khai `z = 1.65` và cho phép cấu hình).

### [CALC-007] Chỉ số Six Sigma (`Sigma Metric`)
- **Liên kết:** `FR-012`, `ALG-006`
- **Inputs:** `tea_pct` (Bước 1), `bias_pct` (`CALC-005`), `cv_obs_pct` (`CALC-004`).
- **Outputs:** `sigma`, `sigma_tier` (`WORLD_CLASS >= 6`, `EXCELLENT [5,6)`, `GOOD [4,5)`, `MARGINAL [3,4)`, `UNACCEPTABLE < 3`).
- **Units & Precision:** Không đơn vị (`σ`); tính `float64`, hiển thị `2` chữ số thập phân.
- **Formula Source:** Chuẩn công khai **Westgard Six Sigma**:
  - $\text{Sigma} = \frac{\text{TEa\%} - |\text{Bias\%}|}{\text{CV\%}_{\text{obs}}}$
- **Thresholds:** `< 3` (không chấp nhận), `3–4` (biên), `4–5` (tốt), `5–6` (xuất sắc), `≥ 6` (đẳng cấp thế giới).
- **Rounding:** Phân hạng `sigma_tier` trên `float64` chưa làm tròn; hiển thị `ROUND_HALF_UP(2)`.
- **Error Conditions:** `cv_obs_pct <= 0` hoặc `null` → `sigma = null` (`ZERO_OR_MISSING_CV`); `tea_pct` trống → `sigma = null` (`MISSING_TEA`).
- **Boundary Cases:** `|Bias%| > TEa%` → `sigma < 0` (vẫn trả số âm trung thực, xếp `UNACCEPTABLE`); `sigma = 6.00` chính xác → `WORLD_CLASS`.
- **Test Vector:** `TEa% = 8.00%`, `|Bias%| = 2.00%`, `CV% = 1.50%` → `Sigma = (8.00 - 2.00) / 1.50 = 4.00` (`GOOD`).
- **Known vs Unknown (`AS-IS`):** Đầu ra Sigma của XN360 chưa quan sát (`UNKNOWN` do không bấm `Tính`).

### [CALC-008] Gợi ý Quy tắc Westgard & Tần suất QC theo Sigma (`Westgard Sigma Rules`)
- **Liên kết:** `FR-012`, `ALG-006`
- **Inputs:** `sigma` (từ `CALC-007`), `n_obs` (`CALC-004`).
- **Outputs:** `recommended_rules[]`, `recommended_qc_per_run`, `recommended_frequency_note`, `confidence_flag` (`PROVISIONAL` nếu `n_obs < 20`).
- **Units & Precision:** Danh sách mã quy tắc và số mức QC/lần chạy.
- **Formula Source:** Bảng quy tắc chuẩn công khai **Westgard Sigma Rules (`CLSI C24-Ed4`)**:
  - `sigma >= 6.0` → `['1_3s']`, `N = 2` mức/lần chạy, tần suất thấp (1 lần/ca hoặc mỗi 1.000 mẫu theo đánh giá rủi ro).
  - `5.0 <= sigma < 6.0` → `['1_3s', '2_2s', 'R_4s']`, `N = 2` mức/lần chạy, tần suất trung bình.
  - `4.0 <= sigma < 5.0` → `['1_3s', '2_2s', 'R_4s', '4_1s']`, `N = 2–4` mức/lần chạy, tần suất cao hơn.
  - `3.0 <= sigma < 4.0` → `['1_3s', '2_2s', 'R_4s', '4_1s', '10_x']`, `N = 4–6` mức/lần chạy, cần rà soát quy trình.
  - `sigma < 3.0` → Cảnh báo phương pháp không đủ năng lực kiểm soát bằng IQC thống kê đơn thuần; yêu cầu cải tiến phương pháp / tăng tối đa tần suất QC.
- **Thresholds:** Đúng 4 mốc `3.0`, `4.0`, `5.0`, `6.0`.
- **Rounding:** So sánh trực tiếp trên `sigma` (`float64`).
- **Error Conditions:** `sigma == null` → trả `recommended_rules = []` kèm lý do thiếu đầu vào.
- **Boundary Cases:** `sigma == 5.0` → vào nhóm `[5.0, 6.0)`; `n_obs < 20` → gắn cờ `PROVISIONAL` (khuyến nghị tích lũy dữ liệu dài hạn theo `CLSI C24`).
- **Test Vector:** `sigma = 4.00`, `n_obs = 60` → `recommended_rules = ['1_3s', '2_2s', 'R_4s', '4_1s']`, `confidence_flag = 'STANDARD'`.
- **Known vs Unknown (`AS-IS`):** Bảng ánh xạ nội bộ của XN360 sau bấm `Tính` là `UNKNOWN` (`EV-003`).
