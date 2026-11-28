# MV EP15-A3 MVP 2 SPECIFICATION — Đặc tả Yêu cầu (`FR-016`–`025`) & Động cơ Tính toán (`CALC-009`–`012`)

- **Phạm vi:** **MVP 2 — `MOD-002` Method Verification (`CLSI EP15-A3` scope)** *(ưu tiên sản phẩm đã chốt `DECIDED` tại `Q-001`, `RL-015`)*.
- **Tính chất tài liệu:** **`TO-BE / PROPOSED`** (Thiết kế độc lập theo chiến lược `CLEAN-ROOM INDEPENDENT RECONSTRUCTION`, không phụ thuộc mã nguồn gốc XN360, `ZERO-CODE POLICY`: không tạo `app/` hay mã nguồn).
- **Cơ sở tham chiếu:** Quan sát hộp đen `EV-002`, `EV-011` (`AS-IS`) kết hợp tiêu chuẩn công khai gốc **`CLSI EP15-A3` (User Verification of Precision and Estimation of Bias)**; thừa kế toàn bộ **`NFR-001`–`NFR-010`** tại `02_Requirements/IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md`.
- **Phạm vi loại trừ ở MVP 2 (để Pha 6B mở rộng):** 7 chuẩn CLSI/ISO khác (`ISO/TS 20914`/`EP29`, `EP06`, `EP28`, `EP17`, `EP12`, `EP09`, `EP26/31`).

---

## Phần A: Yêu cầu Chức năng (`FR-016`–`FR-025` — `TO-BE / PROPOSED`)

### [FR-016] Quản lý Hồ sơ Xác nhận Phương pháp (`Verification Dossier`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-004`), `FEAT-010`, `FEAT-013`, `FEAT-014`, `API-014`, `WF-002`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (tạo/đổi tên/lưu trữ mềm); `QA_REVIEWER` (xem). *(Chi tiết RBAC chờ chốt `Q-006`.)*
- **Điều kiện tiên quyết:** Đã đăng nhập `OAuth2/OIDC` thuộc `tenant_id` hợp lệ.
- **Luồng chính:** Liệt kê, tạo mới, chọn và đổi tên hồ sơ xác nhận phương pháp gắn với `lab_id`; hiển thị trạng thái `DRAFT` / `LOCKED` và hạn mức gói nếu có cấu hình.
- **Luồng thay thế / Ngoại lệ:** Trùng tên hồ sơ trong cùng Lab → `409`; sửa hồ sơ đã chốt → `409 DOSSIER_LOCKED`.
- **Validation:** `title` bắt buộc (`2..160` ký tự), qua bộ lọc chống PII (`NFR-002`).
- **Chuyển trạng thái:** `Draft` → `Locked` (bất biến); `Draft` → `SoftDeleted` ↔ `Restored`.
- **Tiêu chí nghiệm thu:** Tạo/đổi tên hồ sơ ghi đủ `audit_events`, cô lập tuyệt đối theo `tenant_id`.

### [FR-017] Cấu hình Đợt Xác nhận `CLSI EP15-A3` (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-011`, `API-015`, `BR-005`, `ENT-003`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (ghi khi `DRAFT`); `QA_REVIEWER` (xem).
- **Điều kiện tiên quyết:** Hồ sơ đang ở trạng thái `DRAFT`.
- **Luồng chính:** Nhập metadata đợt xác nhận (`analyte`, `unit`, `instrument`, `reagent_lot`) và tham số thống kê (`k` số ngày, `n` số lần lặp/ngày, `alpha`, `decimals`, `n_sample`).
- **Luồng thay thế / Ngoại lệ:** `k ∉ [2, 20]`, `n ∉ [2, 20]`, `alpha ∉ {0.05, 0.01, 0.10}`, `decimals ∉ [0, 5]`, `n_sample ∉ [1, 20]` → `422`.
- **Validation:** Nếu `n_sample` để trống, hệ thống tự tính bằng số mức QC thực tế có dữ liệu hợp lệ (`BR-005`).
- **Chuyển trạng thái:** `Unconfigured` → `Configured(DRAFT)`.
- **Tiêu chí nghiệm thu:** Lưu cấu hình chính xác và đồng bộ kích thước lưới ma trận `k×n` trên UI.

### [FR-018] Nhập Ma trận `k×n`, Dán Excel, Chuyển vị & Quản lý Mức QC (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-011`, `FEAT-016`, `FEAT-017`, `API-016`, `ENT-004`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (khi `DRAFT`).
- **Điều kiện tiên quyết:** Đợt xác nhận đã cấu hình `k`, `n`.
- **Luồng chính:** (1) Thêm/xóa/đổi tên mức QC (khuyến nghị `1..10` mức); (2) Nhập từng ô hoặc dán khối từ Excel (khối `n×k` hoặc 1 cột `k×n` giá trị); (3) Hỗ trợ thao tác `Đảo ngày ↔ lần lặp` (chuyển vị ma trận) và nạp bộ dữ liệu ví dụ tổng hợp (không PII) hoặc `Xóa trắng` có hộp thoại xác nhận; (4) Tự hiển thị `TB NGÀY`.
- **Luồng thay thế / Ngoại lệ:** Chuỗi dán chứa ký tự không phải số hoặc thiếu tối thiểu 2 ngày có dữ liệu → báo lỗi ô cụ thể (`422`); thử sửa khi hồ sơ `LOCKED` → `409`.
- **Validation:** Mỗi ô nhận số thực hữu hạn (hỗ trợ cả dấu `,` và `.`), tối thiểu 2 ngày hợp lệ và `≥ 2` phép đo/ngày để chạy ANOVA.
- **Chuyển trạng thái:** `EmptyMatrix` → `PopulatedMatrix` ↔ `TransposedMatrix`.
- **Tiêu chí nghiệm thu:** Dán khối `5×5` và 1 cột `25` giá trị chuẩn xác 100%; `Xóa trắng` yêu cầu xác nhận và ghi `audit_events`.

### [FR-019] Cấu hình Công bố Độ chụm Nhà sản xuất (`Repeatability` & `Within-Lab`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-011`, `API-016`, `CALC-010`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (khi `DRAFT`).
- **Điều kiện tiên quyết:** Mức QC đã tồn tại.
- **Luồng chính:** Chọn dạng công bố (`CV_PCT` hoặc `SD`) và nhập `claim_repeatability` ($\sigma_R$) và `claim_within_lab` ($\sigma_{WL}$) cho từng mức QC.
- **Luồng thay thế / Ngoại lệ:** Giá trị công bố `≤ 0` → `422`; `claim_within_lab < claim_repeatability` → cảnh báo kiểm tra lại (`WARNING_SWL_LT_SR`).
- **Validation:** Số thực dương (`> 0`), quy đổi tương ứng giữa `SD` và `CV%` dựa trên giá trị trung bình mức đo.
- **Chuyển trạng thái:** `NoClaim` → `ClaimConfigured`.
- **Tiêu chí nghiệm thu:** Lưu và quy đổi nhất quán giữa `CÔNG BỐ SD` và `CÔNG BỐ CV` trên bảng 10 cột.

### [FR-020] Cấu hình Giá trị Đích & 6 Kịch bản Độ đúng (`CLSI EP15-A3` Mục 3.3) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-011`, `API-016`, `BR-006`, `CALC-012`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD` (khi `DRAFT`).
- **Điều kiện tiên quyết:** Mức QC đã tồn tại.
- **Luồng chính:** Nhập `target_value (TV)`, chọn 1 trong **6 kịch bản `SE_RM`** theo `EP15-A3` mục 3.3 (`A1: U & k`, `A2: U & coverage%`, `A3: lower/upper & coverage%`, `A4: standard u`, `BC: PT/peer SD & N_labs`, `DE: conventional u=0`), nhập `allowable_bias` và đơn vị (`%` hoặc đơn vị đo).
- **Luồng thay thế / Ngoại lệ:** Thiếu tham số bắt buộc của kịch bản đang chọn (ví dụ `k <= 0` ở `A1`, `N_labs < 1` ở `BC`, `TV == 0` khi đơn vị sai lệch là `%`) → `422`.
- **Validation:** Tham số độ không đảm bảo không âm (`>= 0`), `coverage_pct ∈ (0, 100)`.
- **Chuyển trạng thái:** `NoTarget` → `TargetScenarioConfigured(A1..DE)`.
- **Tiêu chí nghiệm thu:** Lưu đủ tham số cho cả 6 kịch bản và kiểm tra chặt đầu vào từng nhánh (`TC-047`).

### [FR-021] Tính toán `ANOVA`, `Grubbs`, `UVL` & Độ đúng qua `NumPy/SciPy` (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-012`, `API-017`, `CALC-009`–`012`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER`.
- **Điều kiện tiên quyết:** Ma trận có tối thiểu 2 ngày hợp lệ và cấu hình hợp lệ.
- **Luồng chính:** Gọi `API-017` chạy động cơ thuần hàm `NumPy/SciPy` tính đủ: bảng ANOVA (`MS₁`, `MS₂`, `Tổng`), `s_r`, `s_b`, `s_WL`, bậc tự do Satterthwaite, `F`/`UVL`, kiểm định ngoại lai `Grubbs`, bảng `Độ đúng` (`Bias`, `Bias%`, `SE_x̄`, `SE_RM`, `SE_c`, `df_c`, `m`, `Khoảng xác nhận`), bảng tổng hợp đa mức 9 cột và kết luận (`Đạt` / `Đạt (≤ UVL)` / `Đạt (bias chấp nhận)` / `Không đạt`).
- **Luồng thay thế / Ngoại lệ:** Phát hiện ngoại lai Grubbs → gắn cờ cảnh báo rõ vị trí điểm ngoại lai (không âm thầm xóa dữ liệu gốc); `MS₁ ≤ MS₂` → đặt `s_b = 0`, `s_WL = s_r` theo `EP15-A3`.
- **Validation:** Tính `IEEE 754 float64`, gắn `engine_version` vào phản hồi.
- **Chuyển trạng thái:** `PendingCalculation` → `Calculated(SnapshotReady)`.
- **Tiêu chí nghiệm thu:** Sai số `≤ 1e-6` so với bộ ví dụ chuẩn `CLSI EP15-A3` (`TC-045`–`TC-048`).

### [FR-022] Biểu đồ Kết quả theo Ngày (`Apache ECharts`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-012`, `UI-017`, `ADR-002`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER`.
- **Điều kiện tiên quyết:** Đã có kết quả từ `FR-021`.
- **Luồng chính:** Dựng biểu đồ phân tán theo Ngày `1..k` gồm từng điểm đo, gạch ngang `TB ngày`, đường `TB chung`, đường `TV` + vùng tô `Khoảng xác nhận`, và hai đường đỏ đứt nét `TV ± sai lệch cho phép`.
- **Luồng thay thế / Ngoại lệ:** Không có `TV` → ẩn vùng khoảng xác nhận và hiển thị biểu đồ độ chụm theo ngày bình thường.
- **Validation:** Tọa độ và nhãn giá trị khớp 100% JSON `API-017`.
- **Chuyển trạng thái:** `Empty` → `Rendered(Level_i)`.
- **Tiêu chí nghiệm thu:** Khớp 100% giá trị số giữa biểu đồ, bảng tổng hợp và báo cáo xuất (`TC-018`).

### [FR-023] Chốt Hồ sơ Bất biến & Kiểm tra Mã Xác thực (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-004`), `FEAT-015`, `API-018`, `ENT-002`
- **Tác nhân & Quyền đề xuất:** `LAB_LEAD` (chốt hồ sơ); `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER` (kiểm tra mã).
- **Điều kiện tiên quyết:** Hồ sơ có ít nhất 1 mức đã tính toán hợp lệ.
- **Luồng chính:** Bấm `Chốt hồ sơ` → hệ thống lưu `mv_calculation_runs` bất biến, băm `SHA-256` payload kết quả tạo `verification_code` rút gọn duy nhất, khóa chỉnh sửa (`status = LOCKED`) và ghi `audit_events`; chức năng `Kiểm tra mã` cho phép nhập mã để xác nhận tính toàn vẹn và thời điểm chốt.
- **Luồng thay thế / Ngoại lệ:** Sửa hồ sơ đã chốt → `409 DOSSIER_LOCKED`; mã kiểm tra không tồn tại → `404`.
- **Validation:** Không cho chốt hồ sơ rỗng (`422`).
- **Chuyển trạng thái:** `DRAFT` → `LOCKED(CodeIssued)`.
- **Tiêu chí nghiệm thu:** Chặn 100% ghi sau khi chốt và xác minh mã khớp hash snapshot (`TC-051`).

### [FR-024] Xuất Báo cáo `EP15-A3` (`PDF` / `DOCX`) (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-004`), `FEAT-065`, `API-019`, `TC-018`
- **Tác nhân & Quyền đề xuất:** `LAB_STAFF`, `LAB_LEAD`, `QA_REVIEWER`.
- **Điều kiện tiên quyết:** Hồ sơ có kết quả tính toán hợp lệ (ưu tiên đã `LOCKED`, nếu `DRAFT` gắn dấu `BẢN NHÁP`).
- **Luồng chính:** Xuất báo cáo chuẩn hóa dạng `PDF` hoặc `DOCX` gồm thông tin đợt xác nhận, bảng tổng hợp đa mức, bảng ANOVA, bảng UVL 10 cột, thẻ độ đúng, ảnh biểu đồ theo ngày và mã xác thực hồ sơ.
- **Luồng thay thế / Ngoại lệ:** Hồ sơ chưa có dữ liệu tính → `422`.
- **Validation:** Làm tròn `ROUND_HALF_UP` đồng nhất với `decimals` cấu hình.
- **Chuyển trạng thái:** `Requested` → `Generated` → `Downloaded`.
- **Tiêu chí nghiệm thu:** `100%` số liệu trong `PDF`/`DOCX` khớp JSON `API-017` (`TC-054`).

### [FR-025] Hướng dẫn Chuẩn bị Mẫu Độc lập theo `CLSI EP15-A3` (`TO-BE / PROPOSED`)
- **Truy vết:** `MOD-002` (`SUB-005`), `FEAT-018`
- **Tác nhân & Quyền đề xuất:** Mọi vai trò đã đăng nhập.
- **Điều kiện tiên quyết:** Đang ở màn hình `EP15-A3`.
- **Luồng chính:** Hiển thị khối gập/mở tóm tắt quy trình thực hành chuẩn bị mẫu và chạy thử `5 ngày × 5 lần lặp` do đội ngũ dự án tự biên soạn độc lập từ chuẩn công khai `CLSI EP15-A3` (không sao chép văn bản/video XN360).
- **Luồng thay thế / Ngoại lệ:** Không áp dụng (chỉ đọc).
- **Validation:** Không chứa PII.
- **Chuyển trạng thái:** `Collapsed` ↔ `Expanded`.
- **Tiêu chí nghiệm thu:** Nội dung hiển thị chuẩn trợ năng (`DisclosureTriangle` / `aria-expanded`).

---

## Phần B: Đặc tả Động cơ Tính toán `EP15-A3` (`CALC-009`–`CALC-012` — `TO-BE / PROPOSED`)

> **Nguồn công thức:** Toàn bộ dẫn xuất độc lập từ tiêu chuẩn công khai **`CLSI EP15-A3`**, không khẳng định cài đặt máy chủ nội bộ của XN360.

### [CALC-009] `One-Way ANOVA` — Độ lặp lại (`s_r`), Biến thiên Giữa ngày (`s_b`) & Tái lặp (`s_WL`)
- **Liên kết:** `FR-021`, `ALG-001`
- **Inputs:** Ma trận dữ liệu $x_{ij}$ ($i=1..k$ ngày, $j=1..n_i$ lần lặp/ngày, tổng $N = \sum n_i$).
- **Outputs:** $\bar{x}$, $\bar{x}_i$, `DF₁`, `DF₂`, `SS₁`, `SS₂`, `MS₁`, `MS₂`, `s_r`, `s_b`, `s_WL`, `CV_r%`, `CV_WL%`.
- **Units & Precision:** Đơn vị đo & `%`; tính `float64`, hiển thị `ROUND_HALF_UP(decimals)`.
- **Formula Source (`CLSI EP15-A3` Section 2.3):**
  - $n_0 = \frac{1}{k-1}\left(N - \frac{\sum n_i^2}{N}\right)$ (thiết kế cân bằng: $n_0 = n$)
  - $V_W = \text{MS}_2 = \frac{\text{SS}_2}{N - k}$, $\quad V_B = \max\!\left(0,\ \frac{\text{MS}_1 - \text{MS}_2}{n_0}\right)$
  - $s_r = \sqrt{V_W}$, $\quad s_b = \sqrt{V_B}$, $\quad s_{WL} = \sqrt{V_W + V_B}$
- **Thresholds:** Đạt trực tiếp nếu $s_r \le \sigma_R$ và $s_{WL} \le \sigma_{WL}$; nếu vượt công bố chuyển sang kiểm tra `UVL` (`CALC-010`).
- **Rounding:** `ROUND_HALF_UP(decimals)` chỉ ở tầng trình bày.
- **Error Conditions:** $k < 2$ hoặc $N - k < 1$ → `422 INSUFFICIENT_ANOVA_DF`.
- **Boundary Cases:** $\text{MS}_1 \le \text{MS}_2 \implies V_B = 0,\ s_b = 0,\ s_{WL} = s_r$; thiết kế mất cân bằng (unbalanced $n_i$) dùng $n_0$ tổng quát.
- **Test Vector:** 5 ngày × 5 lần cân bằng với $\bar{x}_i = [5.48, 5.52, 5.50, 5.49, 5.51]$, $\text{SS}_2 = 0.0800$ → $\text{DF}_1 = 4$, $\text{DF}_2 = 20$, $\text{MS}_2 = 0.0040$, $s_r = 0.063246$, $\text{MS}_1 = 0.00125 < \text{MS}_2 \implies s_b = 0$, $s_{WL} = 0.063246$.
- **Known vs Unknown (`AS-IS`):** Bảng ANOVA & kết quả `s_r`/`s_b`/`s_WL` đã `OBSERVED` tại `EV-002`; cách XN360 xử lý ma trận mất cân bằng là `UNKNOWN`.

### [CALC-010] Giới hạn Xác nhận Trên (`UVL`) & Bậc tự do Satterthwaite (`CLSI EP15-A3`)
- **Liên kết:** `FR-019`, `FR-021`, `ALG-001`
- **Inputs:** $s_r$, $s_{WL}$, $\text{MS}_1$, $\text{MS}_2$, $\text{DF}_1$, $\text{DF}_2$, $n_0$, $\sigma_R$, $\sigma_{WL}$, $\alpha$, $N_{\text{sample}}$.
- **Outputs:** $\text{df}_R$, $\text{df}_{WL}$, $F_R$, $F_{WL}$, $\text{UVL}_R$, $\text{UVL}_{WL}$ (SD & CV%), kết luận (`Đạt` / `Đạt (≤ UVL)` / `Không đạt`).
- **Units & Precision:** Đơn vị đo & `%`; `float64`.
- **Formula Source (`CLSI EP15-A3` Section 2.3.4):**
  - $\text{df}_R = N - k$; $\quad \text{df}_{WL} = \frac{(\text{MS}_1 + (n_0 - 1)\text{MS}_2)^2}{\frac{\text{MS}_1^2}{\text{DF}_1} + \frac{((n_0 - 1)\text{MS}_2)^2}{\text{DF}_2}}$ (làm tròn xuống số nguyên gần nhất theo bảng EP15-A3)
  - $F = \sqrt{\frac{\chi^2_{1 - \alpha / N_{\text{sample}},\ \text{df}}}{\text{df}}}$, $\quad \text{UVL} = F \times \sigma_{\text{claim}}$
- **Thresholds:** $s \le \sigma_{\text{claim}}$ → `Đạt`; $\sigma_{\text{claim}} < s \le \text{UVL}$ → `Đạt (≤ UVL)`; $s > \text{UVL}$ → `Không đạt`.
- **Rounding:** `df_WL` nguyên dương tối thiểu `1`; `UVL` làm tròn `ROUND_HALF_UP(decimals)` khi hiển thị.
- **Error Conditions:** $\sigma_{\text{claim}} \le 0$ → `422 INVALID_CLAIM`.
- **Boundary Cases:** $\text{MS}_1 = \text{MS}_2 = 0$ → $s_r = s_{WL} = 0$ (tự động `Đạt`); $N_{\text{sample}} = 1$ (không chia nhỏ $\alpha$) vs $N_{\text{sample}} = 3$ (hiệu chỉnh $\alpha/3$).
- **Test Vector:** $\text{df}_R = 20$, $\alpha = 0.05$, $N_{\text{sample}} = 3 \implies p = 1 - 0.05/3 = 0.983333$, $\chi^2_{p, 20} \approx 35.563 \implies F_R \approx 1.3335$; với $\sigma_R = 0.10 \implies \text{UVL}_R \approx 0.1333$.
- **Known vs Unknown (`AS-IS`):** Các cột `DF`, `HỆ SỐ F`, `UVL SD`, `UVL CV`, `KẾT LUẬN` đã `OBSERVED` tại `EV-002`; hàm làm tròn `df_WL` cụ thể trên server XN360 là `UNKNOWN`.

### [CALC-011] Kiểm định Ngoại lai `Grubbs` 2 phía (`CLSI EP15-A3`)
- **Liên kết:** `FR-021`, `ALG-002`
- **Inputs:** Tập $N$ giá trị đo hợp lệ của 1 mức QC, mức ý nghĩa Grubbs $\alpha_G$ (mặc định `0.01` theo khuyến nghị `CLSI EP15-A3` cho 1% 2 phía, cấu hình được).
- **Outputs:** `G_stat`, `G_crit`, `outlier_indices[]`, `has_outlier`.
- **Units & Precision:** Không đơn vị; hiển thị `3` chữ số thập phân.
- **Formula Source (`CLSI EP15-A3` Appendix B / Grubbs 1969):**
  - $G = \frac{\max_i |x_i - \bar{x}|}{s_{\text{total}}}$, $\quad G_{\text{crit}} = \frac{N - 1}{\sqrt{N}} \sqrt{\frac{t^2_{\alpha_G/(2N),\ N-2}}{N - 2 + t^2_{\alpha_G/(2N),\ N-2}}}$
- **Thresholds:** $G > G_{\text{crit}} \implies$ phát hiện điểm ngoại lai.
- **Rounding:** `ROUND_HALF_UP(3)` khi hiển thị.
- **Error Conditions:** $N < 3$ → trả `G_stat = null` (`INSUFFICIENT_N_GRUBBS`).
- **Boundary Cases:** $s_{\text{total}} = 0 \implies G = 0$, `has_outlier = false`; nếu có ngoại lai chỉ cảnh báo & yêu cầu quyết định người dùng (không tự xóa).
- **Test Vector:** $N = 25$, $\alpha_G = 0.01 \implies G_{\text{crit}} \approx 3.1353$ (khớp ngưỡng chuẩn bảng EP15-A3 & giá trị `3,135` quan sát được ở `EV-002`).
- **Known vs Unknown (`AS-IS`):** Hiển thị `G ≤ 3,135` cho `N = 25` đã `OBSERVED` (`EV-002`); quy trình loại điểm khi có ngoại lai trên XN360 là `UNKNOWN`.

### [CALC-012] Đánh giá Độ đúng 6 Kịch bản (`SE_x̄`, `SE_RM`, `SE_c`, `df_c`, `m`, `Khoảng xác nhận`)
- **Liên kết:** `FR-020`, `FR-021`, `ALG-003`
- **Inputs:** $\bar{x}$, $V_W$, $V_B$, $k$, $n_0$, `TV`, kịch bản `A1..DE` & tham số độ không đảm bảo tương ứng, `allowable_bias`, `alpha`, $N_{\text{sample}}$.
- **Outputs:** `bias_abs`, `bias_pct`, `se_xbar`, `se_rm`, `se_c`, `df_c`, `m_factor`, `vi_lower`, `vi_upper`, `verdict` (`Đạt` | `Đạt (bias chấp nhận)` | `Không đạt`).
- **Units & Precision:** Đơn vị đo & `%`; `float64`.
- **Formula Source (`CLSI EP15-A3` Section 3.3):**
  - $\text{SE}_{\bar{x}} = \sqrt{\frac{n_0 V_B + V_W}{k n_0}}$ (với `df` xấp xỉ $k - 1$ khi $V_B > 0$)
  - 6 nhánh $\text{SE}_{RM}$: `A1`: $U/k_{\text{cov}}$; `A2`: $U/z_{\text{cov}}$; `A3`: $(\text{upper}-\text{lower})/(2 z_{\text{cov}})$; `A4`: $u$; `BC`: $\text{SD}_{\text{peer}}/\sqrt{N_{\text{labs}}}$; `DE`: $0$
  - $\text{SE}_c = \sqrt{\text{SE}_{\bar{x}}^2 + \text{SE}_{RM}^2}$, $\quad m = t_{1 - \alpha/(2 N_{\text{sample}}),\ \text{df}_c}$, $\quad \text{VI} = \text{TV} \pm m \cdot \text{SE}_c$
- **Thresholds:** $\bar{x} \in [\text{VI}_{\text{lower}}, \text{VI}_{\text{upper}}]$ → `Đạt`; ngoài VI nhưng $|\text{Bias}| \le \text{allowable\_bias}$ → `Đạt (bias chấp nhận)`; ngược lại → `Không đạt`.
- **Rounding:** `ROUND_HALF_UP(decimals)` khi hiển thị.
- **Error Conditions:** `TV == 0` với `bias_pct` → `bias_pct = null` (`ZERO_TARGET_VALUE`).
- **Boundary Cases:** Kịch bản `DE` (`SE_RM = 0`) → `SE_c = SE_x̄`, `df_c = df_xbar`.
- **Test Vector:** Kịch bản `DE`, `TV = 5.50`, $\bar{x} = 5.52$, $\text{SE}_{\bar{x}} = 0.02$, $\text{df}_c = 4$, $\alpha = 0.05$, $N_{\text{sample}} = 1 \implies m = t_{0.975, 4} = 2.7764$, $\text{VI} = [5.4445,\ 5.5555] \implies \bar{x} = 5.52$ nằm trong VI (`Đạt`).
- **Known vs Unknown (`AS-IS`):** Các nhãn đầu ra & 6 kịch bản đã `OBSERVED` tại `EV-002`; chi tiết `df_c` Welch-Satterthwaite khi có `SE_RM > 0` trên server XN360 là `UNKNOWN`.
