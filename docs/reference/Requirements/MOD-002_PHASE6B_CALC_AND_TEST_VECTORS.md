# MOD-002 PHASE 6B DEEP SPECIFICATION — Đặc tả Chuyên sâu 7 Nhóm Tiêu chuẩn & Động cơ Tính toán (`CALC-013`–`CALC-022`, Test Vectors `TV-013`–`TV-022`)

- **Phạm vi:** **Pha 6B — `MOD-002` Xác nhận Phương pháp (`Method Verification`)**, mở rộng từ nền `02_Requirements/MOD-002_METHOD_VERIFICATION_STANDARDS_SPEC.md` (`RL-018`) và bổ trợ cho MVP 2 `CLSI EP15-A3` (`02_Requirements/MV_EP15_MVP2_SPECIFICATION.md`, `CALC-009`–`CALC-012`).
- **Phiên bản:** `RL-021` (`2026-11-27`) | **Chiến lược:** `CLEAN-ROOM INDEPENDENT RECONSTRUCTION` (`ZERO-CODE / DOCUMENTATION-FIRST`, `0` tương tác Production).
- **Trạng thái `AS-IS` bảo toàn:** Toàn bộ Mục 2–8 trên XN360 (`SCR-030`–`SCR-036`, `FEAT-019`–`021`) tiếp tục mang nhãn **`ACCESS_RESTRICTED` / `UNKNOWN`** (`EV-002`, cổng `Q-014`/`Q-016`). Không giả định cài đặt máy chủ XN360 giống hệt các đặc tả Clean-Room bên dưới.

> **Quy ước phân tách 4 lớp tri thức bắt buộc (`RL-021` Mục II):**
> - **`[STANDARD]`** — Yêu cầu/nguyên tắc cốt lõi theo chuẩn quốc tế (tóm tắt phương pháp luận độc lập, **KHÔNG tái bản toàn văn tài liệu bản quyền ISO/CLSI**).
> - **`[PRACTICE]`** — Thực hành phòng xét nghiệm phổ biến (EFLM, Westgard QC, hướng dẫn nghề nghiệp) bổ sung cho chuẩn gốc.
> - **`[ASSUMPTION]`** — Giả định thiết kế tạm thời khi tiêu chuẩn cho phép nhiều lựa chọn (cần chốt tại `Q-018`).
> - **`[TO-BE]`** — Đề xuất kiến trúc, giao diện, quy tắc làm tròn và xử lý lỗi cho hệ thống tái xây dựng độc lập (`NumPy + SciPy`, `IEEE 754 float64`).

---

## Phần 1: Đặc tả Chuyên sâu 7 Nhóm Tiêu chuẩn (Đủ 14 Hạng mục / Nhóm)

### Nhóm 1 — `ISO/TS 20914:2019` (Ước tính Độ không đảm bảo đo — `Measurement Uncertainty / MU`)
*(Kèm ghi chú đồng hành `CLSI EP29-A` xuất hiện trên nhãn Tab 2 `EV-002`)*

1. **Phạm vi và mục đích:** `[STANDARD]` Cung cấp hướng dẫn thực hành cho phòng xét nghiệm y khoa để ước tính và biểu diễn độ không đảm bảo đo (`MU`) cho các phép đo định lượng (và phép đo POCT/định tính có bước đo trung gian), đáp ứng điều khoản `7.3.4` của `ISO 15189:2022`.
2. **Khái niệm và thuật ngữ:** Độ không đảm bảo chuẩn ($u$), độ không đảm bảo từ độ chụm tái lặp dài hạn ($u_{Rw}$), độ không đảm bảo giá trị gán chất chuẩn ($u_{\text{cal}}$), thành phần độ không đảm bảo liên quan đến độ chệch ($u_{\text{bias}}$), độ không đảm bảo kết hợp ($u_c$), hệ số phủ ($k$), độ không đảm bảo mở rộng ($U = k \cdot u_c$), mục tiêu độ không đảm bảo tối đa ($u_{\max}$ / $U_{\max}$ theo APS).
3. **Điều kiện áp dụng:** `[STANDARD]` Phương pháp đo đã xác nhận ổn định, có chuỗi dữ liệu nội kiểm (`IQC`) dài hạn phủ nhiều chu kỳ hiệu chuẩn và nhiều lô thuốc thử (thực hành khuyến nghị `≥ 6 tháng` hoặc `≥ 100–180` điểm, `[PRACTICE]`), mẫu IQC có tính tương đương nền phù hợp gần ngưỡng quyết định lâm sàng.
4. **Dữ liệu đầu vào:** Tên xét nghiệm, đơn vị, mức nồng độ đánh giá, tập dữ liệu IQC dài hạn hoặc tóm tắt từng lô `(N_j, mean_j, SD_j)`, thông tin $U_{\text{cal}}$ và $k_{\text{cal}}$ (hoặc $u_{\text{cal}}$) từ nhà sản xuất IVD, tùy chọn thành phần $u_{\text{bias}}$ (khi áp dụng hiệu chỉnh độ chệch hoặc theo chính sách Lab), hệ số phủ $k$ (`2` cho ~95%), và mục tiêu chất lượng $U_{\max}$ (`EFLM`/`CLIA`/lâm sàng).
5. **Các bước phân tích:** (1) Xác định đại lượng đo và mức nồng độ; (2) Tính $u_{Rw}$ từ IQC dài hạn (gộp phương sai có trọng số bậc tự do nếu qua nhiều lô); (3) Chuyển đổi $u_{\text{cal}}$ cùng đơn vị (tuyệt đối hoặc `%`); (4) Đánh giá độ chệch — theo `[STANDARD]` `ISO/TS 20914`, ưu tiên kiểm soát/hiệu chỉnh độ chệch đáng kể về mặt lâm sàng và đưa độ không đảm bảo của bước hiệu chỉnh $u_{\text{bias}}$ vào ngân sách; (5) Tổ hợp bình phương tính $u_c$ và $U$; (6) Đối chiếu $U$ với $U_{\max}$.
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-013`** tại Phần 2 ($u_c = \sqrt{u_{Rw}^2 + u_{\text{cal}}^2 + u_{\text{bias}}^2}$, $U = k \cdot u_c$).
7. **Điều kiện kiểm tra:** `u_Rw > 0`, `u_cal >= 0`, `u_bias >= 0`, `k > 0`, đồng nhất đơn vị (tất cả theo đơn vị nồng độ hoặc tất cả theo `%`).
8. **Tiêu chí đánh giá:** `[STANDARD]`/`[PRACTICE]` Đạt khi $u_c \le u_{\max}$ (hoặc $U \le U_{\max}$); tỷ trọng phương sai $u_i^2 / u_c^2$ giúp nhận diện nguồn đóng góp chính để cải tiến.
9. **Kết quả đầu ra:** Bảng ngân sách độ không đảm bảo đo (Uncertainty Budget), $u_c$ (tuyệt đối & `%`), $U$ (tuyệt đối & `%`), khoảng tin cậy $x \pm U$, tỷ trọng đóng góp từng thành phần (`%`), kết luận `Đạt`/`Không đạt` và chu kỳ rà soát lại.
10. **Trường hợp ngoại lệ:** Nhà sản xuất không cung cấp $u_{\text{cal}}$ → `[TO-BE]` bắt buộc gắn cờ `CAL_UNCERTAINTY_UNAVAILABLE` (không tự động đặt âm thầm `0` mà không ghi chú); dữ liệu IQC `< 30` điểm → gắn cảnh báo `SHORT_TERM_DATA_ONLY`; lẫn lộn đơn vị `%` và đơn vị đo → chặn `422 UNIT_MISMATCH`.
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-013a`** và **`TV-013b`** trong **`CALC-013`**.
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-013`**.
13. **Nguồn tham khảo cụ thể:** `ISO/TS 20914:2019` (*Medical laboratories — Practical guidance for the estimation of measurement uncertainty*, 1st ed., ISO/TC 212, 07/2019); `CLSI EP29-A` (*Expression of Measurement Uncertainty in Laboratory Medicine*, 2012); `EFLM Biological Variation Database` (mục tiêu APS).
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI, trường nhập và lựa chọn giữa `ISO/TS 20914` vs `EP29-A` trên Tab 2 XN360 (`SCR-030` `ACCESS_RESTRICTED`); chính sách xử lý độ chệch chưa hiệu chỉnh (`Q-018`).

---

### Nhóm 2 — `CLSI EP06-Ed2` (Đánh giá Khoảng Tuyến tính — `Linearity`)

1. **Phạm vi và mục đích:** `[STANDARD]` Đánh giá tính tuyến tính của quy trình đo định lượng trên toàn bộ khoảng đo phân tích (`AMI`) bằng cách so sánh độ lệch khỏi đường thẳng tối ưu (`DL`) với sai lệch tuyến tính cho phép (`ADL`).
2. **Khái niệm và thuật ngữ:** Khoảng đo phân tích (`AMI`), nồng độ kỳ vọng / tỷ lệ pha loãng tương đối ($x_i$), hồi quy tuyến tính có trọng số (**Weighted Least Squares — `WLS`**), độ lệch so với đường tuyến tính ($\text{DL}_i = \bar{y}_i - \hat{y}_i$), sai lệch tuyến tính cho phép (`ADL`), khoảng tin cậy 90% hai phía cho $\text{DL}_i$.
3. **Điều kiện áp dụng:** `[STANDARD]` Tối thiểu `5` mức nồng độ (khuyến nghị `5–9` mức) phủ toàn bộ khoảng tuyến tính dự kiến, mỗi mức có ít nhất `2` lần lặp (khuyến nghị `3–4` lần lặp `[PRACTICE]`), mẫu có tính tương đương nền (commutable) và không vượt quá sai số lặp lại kỳ vọng.
4. **Dữ liệu đầu vào:** Định danh xét nghiệm/đơn vị/thiết bị/lô, ngưỡng `ADL` (hỗ trợ ngưỡng hỗn hợp: tuyệt đối tại nồng độ thấp `< X_cut` và `%` tại nồng độ cao `≥ X_cut`), danh sách mức $i = 1..M$ (`M ≥ 5`) gồm nồng độ tương đối/kỳ vọng $x_i$ và tập phép đo lặp $y_{ij}$ ($j = 1..r_i$).
5. **Các bước phân tích:** (1) Tính $\bar{y}_i$, $s_i$, $\text{CV}_i\%$ tại mỗi mức và kiểm tra lặp lại/ngoại lai minh bạch; (2) Xác định trọng số $w_i$ (`[ASSUMPTION]` chuẩn hóa theo phương sai lặp lại $1/s_i^2$ hoặc hàm phương sai làm mượt — xem `Q-018`); (3) Khớp đường thẳng WLS $\hat{y} = \hat{\beta}_0 + \hat{\beta}_1 x$; (4) Tính $\text{DL}_i$, $\%\text{DL}_i$ và sai số chuẩn/khoảng tin cậy; (5) So sánh từng mức với `±ADL` để xác nhận dải tuyến tính `[L_min, L_max]`.
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-014`** tại Phần 2.
7. **Điều kiện kiểm tra:** $M \ge 5$, mỗi mức $r_i \ge 2$, có ít nhất 2 mức $x_i$ khác nhau, $\text{ADL} > 0$, trọng số $w_i > 0$ hữu hạn.
8. **Tiêu chí đánh giá:** `[STANDARD]` Tại mọi mức trong khoảng đánh giá, độ lệch `DL_i` (và giới hạn khoảng tin cậy 90% theo `EP06-Ed2`) nằm trong `[-ADL, +ADL]`; nếu chỉ các mức biên không đạt, có thể xác nhận khoảng tuyến tính thu hẹp `[L_min', L_max']` (tối thiểu 5 mức liên tiếp).
9. **Kết quả đầu ra:** Bảng chi tiết từng mức ($\bar{y}_i, s_i, \text{CV}_i\%, \hat{y}_i, \text{DL}_i, \%\text{DL}_i, \text{CI}, \text{Kết luận}$), phương trình WLS, biểu đồ Quan sát vs Dự đoán, biểu đồ `%DL` kèm dải `±ADL`, và khoảng tuyến tính xác nhận được.
10. **Trường hợp ngoại lệ:** Mức có $s_i = 0$ (mọi lần lặp bằng hệt nhau làm $1/s_i^2 \to \infty$) → `[TO-BE]` áp dụng sàn phương sai làm mượt hoặc fallback OLS kèm cảnh báo `ZERO_LEVEL_VARIANCE_SMOOTHED`; có giá trị dưới ngưỡng đo (`<LoQ`) hoặc trên ngưỡng đo (`>AMR`) → báo lỗi `422 CENSORED_VALUE_NOT_NUMERIC`.
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-014`** trong **`CALC-014`**.
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-014`**.
13. **Nguồn tham khảo cụ thể:** `CLSI EP06-Ed2` (*Evaluation of Linearity of Quantitative Measurement Procedures*, 2nd ed., 24/11/2020; thay `EP06-A`).
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI Tab 3 XN360 (`SCR-031` `ACCESS_RESTRICTED`); chưa rõ XN360 dùng WLS `EP06-Ed2` hay còn dùng đa thức bậc 2/3 kiểu `EP06-A`; lựa chọn hàm trọng số làm mượt WLS (`Q-018`).

---

### Nhóm 3 — `CLSI EP28-A3c` (Xác nhận & Thiết lập Khoảng Tham chiếu — `Reference Intervals`)

1. **Phạm vi và mục đích:** `[STANDARD]` Cung cấp quy trình thống kê chuẩn hóa cho hai nhiệm vụ: (a) **Xác nhận chuyển giao** khoảng tham chiếu công bố (`n = 20` cá thể tham chiếu khỏe mạnh) và (b) **Thiết lập mới** khoảng tham chiếu (`n ≥ 120` cá thể/phân nhóm) bằng phương pháp phi tham số.
2. **Khái niệm và thuật ngữ:** Quần thể tham chiếu khỏe mạnh (mã ẩn danh, **0 PII**), chuyển giao (`transference`), kiểm định ngoại lai **Dixon-Reed (`D/R`)** và **Tukey (`1.5 × IQR`)**, phân vị phi tham số `2.5%` & `97.5%`, khoảng tin cậy 90% của hai giới hạn tham chiếu, phân nhóm (`partitioning` — kiểm định Harris & Boyd).
3. **Điều kiện áp dụng:** `[STANDARD]` Mẫu từ người tham chiếu đạt tiêu chí tuyển chọn định trước, mã hóa ẩn danh (`BR-002`); nhánh xác nhận cần `n = 20` mẫu độc lập (có thể mở rộng vòng 2 thêm 20 mẫu); nhánh thiết lập phi tham số cần tối thiểu `n ≥ 120` mẫu cho mỗi phân nhóm (tuổi/giới).
4. **Dữ liệu đầu vào:** Chế độ (`VERIFY_20` vs `ESTABLISH_120`), kiểu khoảng (`2 phía` `[L, U]` hoặc `1 phía` `≤ U` / `≥ L`), giới hạn công bố (cho nhánh xác nhận), danh sách giá trị đo ẩn danh theo từng phân nhóm.
5. **Các bước phân tích:**
   - **Nhánh Xác nhận (`CALC-015`):** Sắp xếp dữ liệu → kiểm tra ngoại lai Dixon-Reed (`D/R ≥ 1/3`) → người dùng quyết định giữ/thay mẫu ngoại lai (không tự xóa) → đếm số mẫu ngoài khoảng `[L, U]` → áp dụng quy tắc nhị thức (`≤2/20` chấp nhận; `3–4/20` lấy vòng 2 gồm 20 mẫu mới; `≥5/20` từ chối).
   - **Nhánh Thiết lập (`CALC-016`):** Sắp xếp $x_{(1)} \le \dots \le x_{(n)}$ ($n \ge 120$) → kiểm tra ngoại lai → tính bậc thứ tự $r_{\text{low}} = 0.025(n+1)$, $r_{\text{high}} = 0.975(n+1)$ và nội suy tuyến tính → tính khoảng tin cậy 90% phi tham số bằng phân phối nhị thức bậc thứ tự.
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-015`** và **`CALC-016`** tại Phần 2.
7. **Điều kiện kiểm tra:** Nhánh xác nhận yêu cầu đúng `n = 20` mẫu hợp lệ mỗi vòng (nhánh thiết lập yêu cầu `n ≥ 120`); `L < U` đối với khoảng 2 phía; cấm PII trong mã mẫu.
8. **Tiêu chí đánh giá:** `[STANDARD]` Xác nhận đạt nếu `≤ 2/20` (`≤ 10%`) mẫu ngoài khoảng (vòng 1 hoặc vòng 2); thiết lập đạt yêu cầu thống kê khi `n ≥ 120` và độ rộng khoảng tin cậy 90% của giới hạn không vượt quá khuyến nghị so với độ rộng khoảng tham chiếu (`[PRACTICE]` `CI_width / RI_width < 0.20`).
9. **Kết quả đầu ra:** Danh sách ứng viên ngoại lai (`D/R`), bảng số lượng & `%` ngoài khoảng, kết luận chuyển giao, giới hạn tham chiếu dưới/trên + 90% CI (nhánh thiết lập), biểu đồ histogram/dot-plot.
10. **Trường hợp ngoại lệ:** `n < 20` ở nhánh xác nhận → `422 INSUFFICIENT_SAMPLES_EP28`; `20 < n < 120` ở nhánh thiết lập → không chạy phi tham số chuẩn (trả cảnh báo `N_LT_120_NONPARAMETRIC_NOT_RECOMMENDED`); mọi giá trị bằng nhau ($R = 0$) → bỏ qua `D/R` (`R_ZERO_SKIP_DIXON`).
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-015a`**, **`TV-015b`** (`CALC-015`) và **`TV-016`** (`CALC-016`).
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-015`** và **`CALC-016`**.
13. **Nguồn tham khảo cụ thể:** `CLSI EP28-A3c` (*Defining, Establishing, and Verifying Reference Intervals in the Clinical Laboratory*, 3rd ed., 19/10/2010; tái khẳng định 04/2020; mã cũ `C28-A3c`).
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI Tab 4 XN360 (`SCR-032` `ACCESS_RESTRICTED`); chưa rõ XN360 có nhánh thiết lập `n ≥ 120` và kiểm định Harris-Boyd hay chỉ nhánh xác nhận `n = 20`.

---

### Nhóm 4 — `CLSI EP17-A2` (Năng lực Phát hiện — `LoB`, `LoD`, `LoQ`)

1. **Phạm vi và mục đích:** `[STANDARD]` Đánh giá năng lực phát hiện ở vùng nồng độ thấp gồm Giới hạn mẫu trắng (`LoB`), Giới hạn phát hiện (`LoD`) và Giới hạn định lượng (`LoQ`) theo hai cấp độ: **Xác nhận công bố nhà sản xuất (`Verification`)** cho phòng xét nghiệm và **Thiết lập (`Establishment`)**.
2. **Khái niệm và thuật ngữ:** `LoB` (phân vị `1-α`, thường 95% của mẫu trắng), `LoD` (nồng độ thấp nhất phân biệt tin cậy khỏi mẫu trắng ở mức `1-β`, thường 95%), `LoQ` (nồng độ thấp nhất đạt mục tiêu sai số toàn phần `TE` hoặc `CV%`), hệ số hiệu chỉnh bậc tự do $c_p$, độ lệch chuẩn gộp mẫu thấp $\text{SD}_L$.
3. **Điều kiện áp dụng:** `[STANDARD]` Nhánh xác nhận phòng xét nghiệm: tối thiểu `20` phép đo mẫu trắng và `20` phép đo mẫu nồng độ gần `LoD` công bố qua nhiều ngày; nhánh thiết lập: tối thiểu `60` phép đo mẫu trắng và `60` phép đo mẫu thấp trên nhiều mẫu độc lập và `≥ 2` lô thuốc thử.
4. **Dữ liệu đầu vào:** Chế độ (`VERIFY` vs `ESTABLISH`), công bố `LoB`/`LoD`/`LoQ` của NSX, mục tiêu chất lượng `LoQ` (`TE_goal` hoặc `CV_goal`), dữ liệu mẫu trắng theo lô/ngày, dữ liệu mẫu nồng độ thấp (kèm giá trị đích `TV` nếu đánh giá `Bias`/`TE` cho `LoQ`), mức ý nghĩa `α` (`0.05`) và `β` (`0.05`).
5. **Các bước phân tích:**
   - **Xác nhận (`CALC-017` nhánh A):** Kiểm tra tỷ lệ mẫu trắng `≤ LoB_claim` và tỷ lệ mẫu thấp `≥ LoB_claim` so với ngưỡng phần trăm tối thiểu theo phân phối nhị thức (`≥ 85%` tức `≥ 17/20` khi `N = 20`, `α = 0.05`).
   - **Thiết lập `LoB`/`LoD` (`CALC-017` nhánh B):** Kiểm tra tính chuẩn mẫu trắng (tham số vs phi tham số) → tính `LoB` → tính $\text{SD}_L$ gộp của $J$ mẫu thấp (bậc tự do $f = L - J$) → tính $c_p$ → $\text{LoD} = \text{LoB} + c_p \cdot \text{SD}_L$.
   - **Đánh giá `LoQ` (`CALC-018`):** Tính `Bias`, `SD`, `CV%` và `TE` (mô hình Westgard `|Bias| + 2·SD` và `RMS` $\sqrt{\text{Bias}^2 + s^2}$) tại từng mức nồng độ thấp → chọn mức thấp nhất đạt mục tiêu (đồng thời `LoQ ≥ LoD`).
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-017`** và **`CALC-018`** tại Phần 2.
7. **Điều kiện kiểm tra:** `N ≥ 20` cho xác nhận (`≥ 60` khuyến nghị cho thiết lập); `L > J` để bậc tự do $f \ge 1$; `LoD ≥ LoB` và `LoQ ≥ LoD`.
8. **Tiêu chí đánh giá:** `[STANDARD]` Xác nhận `LoB`/`LoD` đạt khi tỷ lệ quan sát `≥` ngưỡng nhị thức theo cỡ mẫu $N$; `LoQ` đạt khi `TE ≤ TE_goal` (hoặc `CV% ≤ CV_goal`) và `LoQ ≥ LoD`.
9. **Kết quả đầu ra:** Giá trị `LoB`, `LoD`, `LoQ` theo từng lô và giá trị đại diện bảo thủ (lớn nhất giữa các lô), tỷ lệ đạt nhị thức, bảng `Bias`/`SD`/`CV%`/`TE` từng mức `LoQ`, biểu đồ phân bố mẫu trắng vs mẫu thấp & precision profile.
10. **Trường hợp ngoại lệ:** Máy phân tích cắt giá trị âm/thấp thành `<0.01` hoặc `0` → `[TO-BE]` cảnh báo `CENSORED_LOW_VALUES_DETECTED` (khuyến nghị dùng giá trị tín hiệu thô chưa cắt hoặc chuyển nhánh phi tham số/Probit); `SD_L = 0` → không thể ước lượng `LoD` tham số hợp lý (`422 ZERO_LOW_SAMPLE_VARIANCE`).
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-017a`**, **`TV-017b`** (`CALC-017`) và **`TV-018`** (`CALC-018`).
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-017`** và **`CALC-018`**.
13. **Nguồn tham khảo cụ thể:** `CLSI EP17-A2` (*Evaluation of Detection Capability for Clinical Laboratory Measurement Procedures*, 2nd ed., 18/06/2012; tái khẳng định 06/2017).
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI Tab 5 XN360 (`SCR-033` `ACCESS_RESTRICTED`); chưa rõ XN360 hỗ trợ Probit hay chỉ nhánh Verification/Classical (`Q-018`).

---

### Nhóm 5 — `CLSI EP12-Ed3` (Đánh giá Xét nghiệm Định tính Nhị phân — `Qualitative / Binary Output`)

1. **Phạm vi và mục đích:** `[STANDARD]` Đánh giá hiệu năng xét nghiệm định tính đầu ra nhị phân (`Dương tính`/`Âm tính`) so với tiêu chuẩn chẩn đoán lâm sàng (`Clinical Reference Standard`) hoặc phương pháp so sánh (`Comparative Method`), bao gồm khoảng tin cậy `Wilson Score` 95% và phân tích vùng gần cut-off (`C50`/`C5`–`C95`).
2. **Khái niệm và thuật ngữ:** Bảng chéo `2×2` `(a, b, c, d)`, **Sensitivity / Specificity** (chỉ dùng khi đối chiếu Tiêu chuẩn chẩn đoán lâm sàng), **PPA / NPA / OPA** (bắt buộc dùng khi đối chiếu Phương pháp so sánh không phải tiêu chuẩn vàng), **Wilson Score 95% CI**, **Cohen's Kappa (`κ`)**, **LR+ / LR-**, **PPV / NPV**, kết quả không xác định (`Equivocal`).
3. **Điều kiện áp dụng:** `[STANDARD]` Tập mẫu bệnh phẩm ẩn danh độc lập (**0 PII**), khuyến nghị bao phủ cả mẫu dương mạnh, dương yếu gần ngưỡng và mẫu âm (`[PRACTICE]` tối thiểu 50 mẫu dương & 50 mẫu âm để độ rộng CI hợp lý).
4. **Dữ liệu đầu vào:** Loại chuẩn đối chiếu (`CLINICAL_REFERENCE` vs `COMPARATIVE_METHOD`), danh sách cặp kết quả ẩn danh `(ref_i, cand_i)` hoặc nhập tổng bảng `2×2` `(a, b, c, d)` + số lượng mẫu `equivocal`, mức tin cậy (`95%`), ngưỡng chấp nhận tối thiểu, và tùy chọn tỷ lệ hiện mắc (`prevalence`).
5. **Các bước phân tích:** (1) Tách báo cáo riêng mẫu `equivocal`/`invalid` (không loại âm thầm); (2) Dựng bảng `2×2`; (3) Tính đúng cặp chỉ số (`Sens`/`Spec` hoặc `PPA`/`NPA`/`OPA`); (4) Tính khoảng tin cậy 95% theo **Wilson Score**; (5) Tính thêm `κ`, `LR+`/`LR-`, `PPV`/`NPV` (nếu có `prevalence`); (6) So sánh với ngưỡng chấp nhận.
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-019`** tại Phần 2.
7. **Điều kiện kiểm tra:** $a, b, c, d \in \mathbb{Z}_{\ge 0}$, $a + c > 0$ (để tính `Sens`/`PPA`), $b + d > 0$ (để tính `Spec`/`NPA`), `prevalence ∈ (0, 1)` nếu nhập.
8. **Tiêu chí đánh giá:** `[STANDARD]`/`[PRACTICE]` Dùng đúng thuật ngữ theo loại chuẩn đối chiếu; so sánh ước lượng điểm và giới hạn dưới của 95% Wilson CI với yêu cầu hiệu năng công bố.
9. **Kết quả đầu ra:** Bảng `2×2`, bảng chỉ số kèm 95% Wilson CI, tỷ lệ mẫu `equivocal`, `Cohen's Kappa`, `LR+`/`LR-`, `PPV`/`NPV`, biểu đồ Forest/Error-bar và kết luận đạt/không đạt.
10. **Trường hợp ngoại lệ:** Mẫu số `a + c = 0` hoặc `b + d = 0` → trả `null` kèm mã `ZERO_CLASS_DENOMINATOR`; `p_e = 1` trong Kappa → `kappa = null` (`UNDEFINED_KAPPA_ZERO_VARIANCE`); nhập tỷ lệ hiện mắc ngoài `(0, 1)` → `422`.
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-019`** trong **`CALC-019`**.
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-019`**.
13. **Nguồn tham khảo cụ thể:** `CLSI EP12-Ed3` (*Evaluation of Qualitative, Binary Output Examination Performance*, 3rd ed., 07/03/2023; thay `EP12-A2`).
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI Tab 6 XN360 (`SCR-034` `ACCESS_RESTRICTED`); phạm vi mô-đun `C5`–`C95` & McNemar cho hai xét nghiệm ghép cặp (`Q-018`).

---

### Nhóm 6 — `CLSI EP09c` (So sánh Phương pháp Đo & Ước lượng Độ chệch — `Method Comparison`)

1. **Phạm vi và mục đích:** `[STANDARD]` So sánh hai quy trình đo định lượng trên mẫu bệnh nhân ẩn danh (phương pháp so sánh $X$ vs phương pháp thử nghiệm $Y$) và ước lượng độ chệch (`Bias`) tại các ngưỡng quyết định y khoa ($X_c$).
2. **Khái niệm và thuật ngữ:** Biểu đồ sai khác **Bland-Altman** (tuyệt đối $Y-X$ và tương đối $(Y-X)/X\%$ hoặc $(Y-X)/\text{Mean}\%$), giới hạn đồng thuận (`LoA`), hồi quy **Passing-Bablok** (phi tham số), hồi quy **Deming** & **Weighted Deming** (có sai số trên cả $X$ và $Y$), kiểm định tuyến tính **Cusum**, ngưỡng quyết định y khoa (**Medical Decision Level — `MDL` / $X_c$**), khoảng tin cậy 95% bằng Bootstrap/Jackknife.
3. **Điều kiện áp dụng:** `[STANDARD]` Tối thiểu **`N ≥ 40`** mẫu bệnh nhân ẩn danh (nhánh phòng xét nghiệm; `N ≥ 100` cho nhánh nhà sản xuất), phân bố đều phủ toàn dải đo lâm sàng, chạy trong cùng khoảng thời gian ngắn để tránh thay đổi độ ổn định mẫu; cấm PII (`BR-002`).
4. **Dữ liệu đầu vào:** Định danh xét nghiệm/đơn vị, tên phương pháp $X$ và $Y$, cặp giá trị ẩn danh $(x_i, y_i)$ ($i = 1..N$, hỗ trợ dán Excel), tỷ số phương sai sai số $\lambda = \sigma_x^2/\sigma_y^2$ (mặc định `1.0` cho Deming khi chưa nhập riêng `[ASSUMPTION]`), danh sách ngưỡng quyết định $X_c$ và ngưỡng độ chệch cho phép (`±Allowable Bias`).
5. **Các bước phân tích:** (1) Dựng đồ thị phân tán ($Y$ vs $X$) và Bland-Altman (tuyệt đối & `%` — **`CALC-020`**) để nhận diện cấu trúc sai số (hằng số vs tỷ lệ) và ngoại lai; (2) Chạy hồi quy phù hợp (**Passing-Bablok** / **Deming** / **Weighted Deming** — **`CALC-021`**) + kiểm tra Cusum; (3) Tính độ chệch dự đoán $\hat{B}(X_c)$ và khoảng tin cậy 95% tại từng $X_c$; (4) So sánh với `±Allowable Bias`.
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-020`** và **`CALC-021`** tại Phần 2.
7. **Điều kiện kiểm tra:** Khuyến nghị cứng `N ≥ 40` (nếu `10 ≤ N < 40` vẫn tính trong `TO-BE` nhưng gắn cờ `LOW_N_EP09_LT_40`); không có $x_i = 0$ khi tính sai khác `%`; kiểm tra $r$ để cảnh báo dải đo hẹp ($r < 0.975$ `[PRACTICE]`), không dùng $r$ để kết luận đạt/không đạt.
8. **Tiêu chí đánh giá:** `[STANDARD]` Tại mọi ngưỡng quyết định y khoa $X_c$, khoảng tin cậy 95% của $\hat{B}(X_c)$ (hoặc ước lượng điểm theo tiêu chí phê duyệt của Lab) nằm trong giới hạn độ chệch lâm sàng cho phép (`±Allowable Bias` / `±TEa`).
9. **Kết quả đầu ra:** Biểu đồ phân tán + đường hồi quy/CI + đường $Y=X$, biểu đồ Bland-Altman tuyệt đối & `%`, bảng tham số hồi quy (`Slope`, `Intercept`, 95% CI, `Cusum p`), bảng Bias tại từng $X_c$ kèm kết luận.
10. **Trường hợp ngoại lệ:** Hai điểm có $x_i = x_j$ và $y_i = y_j$ trong Passing-Bablok → loại cặp $(i,j)$ khỏi tập hệ số góc đôi; `slope = -1` trong Passing-Bablok → loại theo định nghĩa thuật toán; `x_i = 0` → bỏ qua `%d_i` tại điểm đó kèm cảnh báo.
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-020`** (`CALC-020`) và **`TV-021`** (`CALC-021`).
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-020`** và **`CALC-021`**.
13. **Nguồn tham khảo cụ thể:** `CLSI EP09c` (*Measurement Procedure Comparison and Bias Estimation Using Patient Samples*, 3rd ed., 20/06/2018); Passing & Bablok (1983), *J Clin Chem Clin Biochem*; Bland & Altman (1986), *Lancet*.
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI Tab 7 XN360 (`SCR-035` `ACCESS_RESTRICTED`); lựa chọn hồi quy mặc định & seed Bootstrap cố định (`Q-018`).

---

### Nhóm 7 — `CLSI EP26-Ed2` (Đánh giá Thay đổi Lô Thuốc thử — `Reagent Lot Change`)
*(Kèm lưu ý `CLSI EP31-A-IR`/`EP31-Ed2` về so sánh đa máy trên nhãn Tab 8 `EV-002`)*

1. **Phạm vi và mục đích:** `[STANDARD]` Đánh giá mức độ chấp nhận được của lô thuốc thử mới so với lô thuốc thử đang sử dụng bằng mẫu bệnh nhân ẩn danh nhằm phát hiện sự dịch chuyển đáng kể về mặt lâm sàng và kiểm soát xu hướng trôi tích lũy qua nhiều lô liên tiếp (`lot-to-lot drift`).
2. **Khái niệm và thuật ngữ:** Sai lệch tới hạn (**Critical Difference — `CD`**), giới hạn bác bỏ (**Rejection Limit — `RL`**), độ chụm lặp lại ($s_r$) và tái lặp ($s_{WL}$), mức rủi ro loại I ($\alpha$, thường `0.05`), lực thống kê ($1 - \beta$, thường `80%–90%`), cỡ mẫu bệnh nhân cần thiết ($N$), độ trôi tích lũy qua nhiều lô (**Cumulative Drift**).
3. **Điều kiện áp dụng:** `[STANDARD]` Bắt buộc dùng **mẫu bệnh nhân ẩn danh** (không dùng vật liệu QC thay thế do hiệu ứng nền mẫu / không tương đương nền), chạy song song cùng mẫu trên Lô hiện hành ($X$) và Lô ứng viên ($Y$) tại các dải nồng độ quyết định lâm sàng; cấm PII (`BR-002`).
4. **Dữ liệu đầu vào:** Định danh xét nghiệm/đơn vị/thiết bị, mã Lô hiện hành & Lô mới, độ chụm lịch sử ($s_r, s_{WL}$), `CD` (tuyệt đối hoặc `%`) cho từng dải nồng độ, $\alpha$, $1-\beta$, danh sách cặp đo $(x_i, y_i)$ và lịch sử $\bar{d}$ của các đợt đổi lô trước đó.
5. **Các bước phân tích:** (1) Xác định `CD`, cỡ mẫu $N$ và ngưỡng bác bỏ `RL` theo độ chụm nền & $(\alpha, \beta)$; (2) Chạy song song mẫu bệnh nhân trên 2 lô; (3) Tính $d_i = y_i - x_i$ (hoặc `%d_i`), $\bar{d}$ và $s_d$ theo từng dải nồng độ (**`CALC-022`**); (4) So sánh $|\bar{d}|$ với `RL`; (5) Cộng dồn vào chuỗi trôi tích lũy lịch sử để cảnh báo nếu tổng độ trôi tiến sát hoặc vượt `CD`.
6. **Công thức và thuật toán:** Xem chi tiết **`CALC-022`** tại Phần 2.
7. **Điều kiện kiểm tra:** $N \ge 3$ (tối ưu theo thiết kế `EP26-Ed2`), $\text{CD} > 0$, $0 < \text{RL} \le \text{CD}$, mẫu bệnh nhân ẩn danh không PII.
8. **Tiêu chí đánh giá:** `[STANDARD]` Chấp nhận lô mới nếu tại mọi dải nồng độ $|\bar{d}| \le \text{RL}$ (và không có mẫu cá biệt lệch nghiêm trọng bất thường); `[PRACTICE]`/`[STANDARD]` kích hoạt cảnh báo nếu tổng độ trôi tích lũy qua các lô liên tiếp `≥ CD`.
9. **Kết quả đầu ra:** Cỡ mẫu đề xuất & `RL`, bảng sai khác từng mẫu và trung bình $\bar{d}$ theo từng mức nồng độ, biểu đồ sai khác kèm vạch `±RL`/`±CD`, biểu đồ trôi tích lũy theo chuỗi lô, kết luận `Chấp nhận lô mới` / `Từ chối lô mới`.
10. **Trường hợp ngoại lệ:** $x_i = 0$ khi đánh giá `%` → `422 ZERO_CURRENT_LOT_VALUE`; dùng cỡ mẫu nhỏ hơn cỡ mẫu thiết kế → gắn cờ cảnh báo `UNDERPOWERED_LOT_CHECK`; mất chuỗi lịch sử lô trước → chỉ đánh giá đợt hiện tại và đánh dấu `CUMULATIVE_DRIFT_BASELINE_RESET`.
11. **Test vectors có dữ liệu minh họa:** Xem **`TV-022`** trong **`CALC-022`**.
12. **Expected results và cách tính:** Xem lời giải từng bước trong **`CALC-022`**.
13. **Nguồn tham khảo cụ thể:** `CLSI EP26-Ed2` (*User Evaluation of Acceptability of a Reagent Lot Change*, 2nd ed., 2022; thay `EP26-A` 2013/2014); `CLSI EP31-Ed2` (*Verification of Comparability of Patient Results Within One Health Care System*, thay `EP31-A-IR` 2012).
14. **Những điểm chưa xác định (`UNKNOWN`):** Toàn bộ UI Tab 8 XN360 (`SCR-036` `ACCESS_RESTRICTED`); chưa rõ XN360 gộp hay tách `EP26-Ed2` với `EP31-A-IR` (`Q-018`).

---

## Phần 2: Đặc tả Chi tiết 10 Phép tính Mới (`CALC-013`–`CALC-022` — Đủ 16 Hạng mục / Phép tính)

*(Quy ước chung `[TO-BE]`: Toàn bộ động cơ `calc-engine` thực thi thuần hàm trên `NumPy + SciPy` dùng độ chính xác `IEEE 754 float64`; chỉ làm tròn `ROUND_HALF_UP` tại tầng trình bày; mọi test vector bên dưới đều sử dụng **dữ liệu tổng hợp 100% không PII** và đã được kiểm tra số học chính xác.)*

---

### [CALC-013] Độ không đảm bảo đo Kết hợp & Mở rộng Top-Down (`ISO/TS 20914`)
- **Calculation ID:** `CALC-013`
- **Tên phép tính:** Top-Down Combined & Expanded Measurement Uncertainty (`u_c`, `U`)
- **Mục đích:** Ước tính độ không đảm bảo chuẩn kết hợp, độ không đảm bảo mở rộng và tỷ trọng đóng góp phương sai từ IQC dài hạn, calibrator và thành phần độ chệch (nếu áp dụng).
- **Nguồn khoa học:** `[STANDARD]` `ISO/TS 20914:2019`; `[PRACTICE]` `EFLM Biological Variation` (mục tiêu $U_{\max}$).
- **Input variables:** `u_rw` ($u_{Rw}$, độ không đảm bảo tái lặp dài hạn), `U_cal` (tùy chọn), `k_cal` (tùy chọn, mặc định `2.0`), hoặc `u_cal` trực tiếp; `u_bias` (mặc định `0.0` nếu không áp dụng); `k_cov` (mặc định `2.0`); `concentration` ($x$, tùy chọn để quy đổi `%`); `U_max` (mục tiêu, tùy chọn); `unit_mode` (`ABSOLUTE` | `PERCENT`).
- **Formula:**
  - $u_{\text{cal}} = \frac{U_{\text{cal}}}{k_{\text{cal}}}$ (nếu nhập $U_{\text{cal}}$)
  - $u_c = \sqrt{u_{Rw}^2 + u_{\text{cal}}^2 + u_{\text{bias}}^2}$
  - $U = k_{\text{cov}} \cdot u_c$; $\quad U\% = \frac{U}{|x|} \times 100$ (khi `unit_mode = ABSOLUTE` và $x \neq 0$)
  - $\text{Share}_i\% = \frac{u_i^2}{u_c^2} \times 100$
- **Units:** Đơn vị nồng độ (`mmol/L`, `mg/dL`, `U/L`...) hoặc `%` (bắt buộc đồng nhất tất cả đầu vào).
- **Preconditions:** Dữ liệu IQC dài hạn đã được loại trừ điểm lỗi hợp lệ; đơn vị các thành phần đã đồng nhất.
- **Validation rules:** `u_rw > 0`, `u_cal >= 0`, `u_bias >= 0`, `k_cal > 0`, `k_cov > 0`, `U_max > 0` (nếu có).
- **Calculation steps:** (1) Kiểm tra đồng nhất đơn vị; (2) Tính `u_cal` nếu nhập dạng mở rộng; (3) Tính tổng bình phương phương sai $u_c^2$; (4) Lấy căn bậc hai ra $u_c$; (5) Tính tỷ trọng từng thành phần; (6) Nhân `k_cov` ra $U$ và so sánh $U \le U_{\max}$.
- **Expected output:** `{ u_rw, u_cal, u_bias, u_c, U, U_pct, variance_shares_pct, meets_target, flags[] }`.
- **Rounding rules:** Tính `float64`; hiển thị `ROUND_HALF_UP(3)` cho $u_c, U$ tuyệt đối và `ROUND_HALF_UP(2)` cho `%`.
- **Boundary cases:** `u_cal = null` → tính với `0` nhưng bắt buộc gắn cờ `CAL_UNCERTAINTY_UNAVAILABLE`; `x = 0` → `U_pct = null`; `U == U_max` → `meets_target = true`.
- **Error handling:** `u_rw <= 0` → `422 INVALID_URW`; trộn lẫn đơn vị → `422 UNIT_MISMATCH`.
- **Test vectors:**
  - **`TV-013a` (Khớp chính xác không `u_bias`):** `x = 5.50 mmol/L`, `u_rw = 0.080`, `U_cal = 0.120`, `k_cal = 2` (`u_cal = 0.060`), `u_bias = 0.000`, `k_cov = 2`, `U_max = 0.250`.
    - *Cách tính & Expected:* $u_c = \sqrt{0.080^2 + 0.060^2} = \sqrt{0.0064 + 0.0036} = \sqrt{0.0100} = 0.1000\ \text{mmol/L}$; tỷ trọng `u_rw = 64.00%`, `u_cal = 36.00%`; $U = 2 \times 0.1000 = 0.2000\ \text{mmol/L}$ (`U% = 3.64%`); `0.200 ≤ 0.250` → **`meets_target = true`**.
  - **`TV-013b` (Có `u_bias`):** `u_rw = 0.080`, `u_cal = 0.030`, `u_bias = 0.040`, `k_cov = 2`.
    - *Cách tính & Expected:* $u_c^2 = 0.0064 + 0.0009 + 0.0016 = 0.0089 \implies u_c = 0.094340$ (hiển thị `0.094`), $U = 0.188680$ (hiển thị `0.189`); tỷ trọng `u_rw = 71.91%`, `u_cal = 10.11%`, `u_bias = 17.98%`.
- **Limitations:** Không tự động xử lý độ chệch chưa hiệu chỉnh; khi số điểm IQC nhỏ (`<30`), hệ số `k = 2` chỉ là xấp xỉ (`[ASSUMPTION]` mở rộng Welch-Satterthwaite chờ chốt `Q-018`).

---

### [CALC-014] Hồi quy Tuyến tính có Trọng số (`WLS`) & Độ lệch khỏi Đường Tuyến tính (`CLSI EP06-Ed2`)
- **Calculation ID:** `CALC-014`
- **Tên phép tính:** Weighted Least Squares Regression & Deviation from Linearity (`DL`, `%DL`)
- **Mục đích:** Khớp đường thẳng tuyến tính có trọng số trên các mức nồng độ pha loãng và đánh giá độ lệch từng mức so với `ADL`.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP06-Ed2` (2020); `[ASSUMPTION]` trọng số nghịch đảo phương sai $w_i = r_i / s_i^2$ (hoặc sàn phương sai làm mượt khi $s_i = 0$).
- **Input variables:** Mảng mức `levels[{ x_i, replicates[] }]` ($M \ge 5$), `adl_pct` (và tùy chọn `adl_abs`, `adl_cutoff`), `confidence_level` (mặc định `0.90`).
- **Formula:**
  - $\bar{y}_i = \frac{1}{r_i}\sum_{j=1}^{r_i} y_{ij}$, $\quad s_i^2 = \frac{1}{r_i - 1}\sum_{j=1}^{r_i}(y_{ij}-\bar{y}_i)^2$, $\quad w_i = \frac{r_i}{s_i^2}$
  - $\bar{x}_w = \frac{\sum w_i x_i}{\sum w_i}$, $\quad \bar{y}_w = \frac{\sum w_i \bar{y}_i}{\sum w_i}$
  - $\hat{\beta}_1 = \frac{\sum w_i (x_i - \bar{x}_w)(\bar{y}_i - \bar{y}_w)}{\sum w_i (x_i - \bar{x}_w)^2}$, $\quad \hat{\beta}_0 = \bar{y}_w - \hat{\beta}_1 \bar{x}_w$
  - $\hat{y}_i = \hat{\beta}_0 + \hat{\beta}_1 x_i$, $\quad \text{DL}_i = \bar{y}_i - \hat{y}_i$, $\quad \%\text{DL}_i = \frac{\text{DL}_i}{\hat{y}_i} \times 100$
- **Units:** Đơn vị của đại lượng đo & `%`.
- **Preconditions:** Tối thiểu 5 mức nồng độ, mỗi mức `≥ 2` lần lặp.
- **Validation rules:** `M >= 5`, `r_i >= 2`, `adl_pct > 0`, tất cả $x_i, y_{ij}$ hữu hạn, $\sum w_i(x_i-\bar{x}_w)^2 > 0$.
- **Calculation steps:** (1) Tính $\bar{y}_i, s_i, \text{CV}_i\%$ cho từng mức; (2) Tính trọng số $w_i$; (3) Tính $\hat{\beta}_1, \hat{\beta}_0$ WLS; (4) Tính $\hat{y}_i, \text{DL}_i, \%\text{DL}_i$ và `SE`/`CI` độ lệch; (5) So sánh từng mức với `±ADL` để kết luận khoảng tuyến tính `[L_min, L_max]`.
- **Expected output:** `{ slope, intercept, level_results[{ x_i, mean_y, sd_y, pred_y, dl_abs, dl_pct, pass }], verified_range }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(2)` cho `%DL` và theo `decimals` cấu hình cho giá trị đo.
- **Boundary cases:** Mọi $s_i$ bằng nhau → WLS trùng OLS; có $s_i = 0$ → áp dụng sàn phương sai làm mượt và gắn cờ `ZERO_LEVEL_VARIANCE_SMOOTHED`; $\hat{y}_i = 0$ → `dl_pct = null`.
- **Error handling:** `M < 5` → `422 INSUFFICIENT_LEVELS_EP06`; giá trị `<LoQ` dạng chuỗi → `422 NON_NUMERIC_MEASUREMENT`.
- **Test vectors (`TV-014`):** 5 mức $x = [10, 20, 30, 40, 50]$, mỗi mức $r_i = 3$, phương sai đồng nhất $s_i = 0.20$ ($w_i$ bằng nhau), trung bình quan sát $\bar{y} = [10.10, 20.00, 30.20, 39.90, 49.80]$, `ADL = ±5.0%`.
  - *Cách tính & Expected:* $\bar{x}_w = 30.00$, $\bar{y}_w = 30.00$, $\sum(x_i-\bar{x}_w)^2 = 1000$, $\sum(x_i-\bar{x}_w)(\bar{y}_i-\bar{y}_w) = 398 + 100 + 0 + 99 + 396 = 993 \implies \hat{\beta}_1 = 0.9930$, $\hat{\beta}_0 = 30 - 0.993(30) = 0.2100$.
  - $\hat{y} = [10.14, 20.07, 30.00, 39.93, 49.86]$; $\text{DL} = [-0.04, -0.07, +0.20, -0.03, -0.06]$; $\%\text{DL} = [-0.39\%, -0.35\%, +0.67\%, -0.08\%, -0.12\%]$; toàn bộ `|%DL| ≤ 5.0%` → **`LINEAR / PASS` trên `[10, 50]`**.
- **Limitations:** Không thay thế đánh giá tính tương đương nền mẫu; hàm làm mượt phương sai cho mẫu lặp ít cần chốt chi tiết tại `Q-018`.

---

### [CALC-015] Kiểm định Ngoại lai `Dixon-Reed` & Xác nhận Khoảng Tham chiếu `n = 20` (`CLSI EP28-A3c`)
- **Calculation ID:** `CALC-015`
- **Tên phép tính:** Dixon-Reed `D/R` Outlier Check & Reference Interval Transference Verification (`n = 20`)
- **Mục đích:** Sàng lọc giá trị cực trị khả nghi và quyết định chấp nhận hay từ chối chuyển giao khoảng tham chiếu công bố trên 20 mẫu tham chiếu ẩn danh.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP28-A3c` (2010, tái khẳng định 2020).
- **Input variables:** Mảng `values[20]` (số thực), `claimed_lower` (tùy chọn với 1 phía), `claimed_upper` (tùy chọn với 1 phía), `round_no` (`1` | `2`).
- **Formula:**
  - Sắp xếp $x_{(1)} \le x_{(2)} \le \dots \le x_{(n)}$; $R = x_{(n)} - x_{(1)}$
  - $D_{\text{low}} = x_{(2)} - x_{(1)}$, $\quad D_{\text{high}} = x_{(n)} - x_{(n-1)}$; ngoại lai nếu $D / R \ge 1/3$
  - Đếm $k_{\text{out}} = \#\{i : x_i < L \lor x_i > U\}$
- **Units:** Đơn vị của xét nghiệm (`D/R` không đơn vị).
- **Preconditions:** 20 cá thể tham chiếu khỏe mạnh ẩn danh (0 PII).
- **Validation rules:** `len(values) == 20`; ít nhất 1 trong `claimed_lower`/`claimed_upper` phải có; nếu có cả hai thì `claimed_lower < claimed_upper`.
- **Calculation steps:** (1) Sắp xếp tăng dần; (2) Tính $R, D_{\text{low}}/R, D_{\text{high}}/R$ và gắn cờ ứng viên ngoại lai (không tự xóa); (3) Đếm $k_{\text{out}}$ ngoài khoảng; (4) Áp dụng quy tắc `EP28`: vòng 1 (`≤2`: `ACCEPT`; `3–4`: `COLLECT_SECOND_20`; `≥5`: `REJECT`); vòng 2 (`≤2`: `ACCEPT`; `≥3`: `REJECT`).
- **Expected output:** `{ n, dr_low, dr_high, outlier_flags[], outside_count, outside_pct, verdict }`.
- **Rounding rules:** `D/R` hiển thị `ROUND_HALF_UP(4)`; so sánh ngưỡng `1/3` trên `float64`.
- **Boundary cases:** $x_i == L$ hoặc $x_i == U$ nằm **trong** khoảng (không tính là ngoài khoảng); $R = 0$ → bỏ qua kiểm định Dixon-Reed.
- **Error handling:** `len(values) != 20` → `422 INVALID_VERIFICATION_SAMPLE_SIZE`; `L >= U` → `422 INVALID_INTERVAL`.
- **Test vectors:**
  - **`TV-015a` (Đạt chuyển giao):** `claimed = [3.90, 5.60]`, `values = [3.85, 4.10, 4.20, 4.30, 4.40, 4.50, 4.60, 4.70, 4.80, 4.90, 5.00, 5.05, 5.10, 5.15, 5.20, 5.25, 5.30, 5.40, 5.50, 5.70]`.
    - *Cách tính & Expected:* $R = 5.70 - 3.85 = 1.85$; $D_{\text{low}}/R = 0.25/1.85 = 0.1351 < 0.3333$; $D_{\text{high}}/R = 0.20/1.85 = 0.1081 < 0.3333$ → `0` ngoại lai; ngoài khoảng gồm `3.85` và `5.70` → `outside_count = 2` (`10.0%`) → **`ACCEPT_TRANSFERENCE`**.
  - **`TV-015b` (Phát hiện ngoại lai):** Thay giá trị cuối `5.70` thành `6.90` → $R = 3.05$, $D_{\text{high}} = 6.90 - 5.50 = 1.40$, $D_{\text{high}}/R = 0.4590 \ge 1/3$ → **`OUTLIER_FLAGGED` tại `6.90`**.
- **Limitations:** Dixon-Reed kém nhạy khi có từ 2 ngoại lai đứng sát nhau ở cùng một phía (`[PRACTICE]` kết hợp kiểm tra Tukey trên UI).

---

### [CALC-016] Thiết lập Khoảng Tham chiếu Phi tham số `n ≥ 120` (`CLSI EP28-A3c`)
- **Calculation ID:** `CALC-016`
- **Tên phép tính:** Non-Parametric Reference Interval Establishment & 90% Order-Statistic Confidence Intervals
- **Mục đích:** Ước lượng giới hạn tham chiếu phân vị `2.5%` và `97.5%` cùng khoảng tin cậy 90% không giả định phân phối chuẩn.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP28-A3c` (2010, tái khẳng định 2020).
- **Input variables:** Mảng `values[]` ($n \ge 120$ số thực, ẩn danh 0 PII).
- **Formula:**
  - Sắp xếp $x_{(1)} \le \dots \le x_{(n)}$
  - $r_{\text{low}} = 0.025(n + 1)$, $\quad r_{\text{high}} = 0.975(n + 1)$
  - Nội suy tuyến tính giữa $x_{(\lfloor r \rfloor)}$ và $x_{(\lceil r \rceil)}$: $\hat{L} = x_{(k)} + (r - k)(x_{(k+1)} - x_{(k)})$
  - 90% CI phi tham số của giới hạn dưới `[x_(l1), x_(l2)]` tìm theo phân phối nhị thức $\text{Binomial}(n, 0.025)$ sao cho $P(l_1 \le K < l_2) \ge 0.90$ (tương ứng đối xứng cho giới hạn trên `[x_(n+1-l2), x_(n+1-l1)]`).
- **Units:** Đơn vị của xét nghiệm.
- **Preconditions:** $n \ge 120$ mẫu tham chiếu độc lập thuộc cùng 1 phân nhóm sau khi đã rà soát ngoại lai.
- **Validation rules:** `n >= 120`, mọi giá trị là số thực hữu hạn.
- **Calculation steps:** (1) Sắp xếp mảng; (2) Tính $r_{\text{low}}, r_{\text{high}}$ và nội suy $\hat{L}, \hat{U}$; (3) Tính chỉ số bậc thứ tự cho 90% CI qua hàm CDF nhị thức `scipy.stats.binom`; (4) Tính tỷ số `CI_width / RI_width`.
- **Expected output:** `{ n, lower_limit, lower_ci_90: [l_lo, l_hi], upper_limit, upper_ci_90: [u_lo, u_hi], ci_to_ri_ratio }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(decimals)`.
- **Boundary cases:** `n = 120` → chỉ số bậc 90% CI chính xác là `(1, 7)` cho giới hạn dưới và `(114, 120)` cho giới hạn trên (xác suất phủ nhị thức $\approx 91.99\% \ge 90\%$).
- **Error handling:** `n < 120` → `422 INSUFFICIENT_N_NONPARAMETRIC` (yêu cầu `≥ 120`).
- **Test vectors (`TV-016`):** Tập `n = 120` giá trị đã sắp xếp có các bậc biên $x_{(1)}=3.70, x_{(3)}=3.90, x_{(4)}=4.00, x_{(7)}=4.15, x_{(114)}=5.40, x_{(117)}=5.50, x_{(118)}=5.60, x_{(120)}=5.80$.
  - *Cách tính & Expected:* $r_{\text{low}} = 0.025 \times 121 = 3.025 \implies \hat{L} = 3.90 + 0.025(4.00 - 3.90) = 3.9025$ (90% CI: `[3.70, 4.15]`); $r_{\text{high}} = 0.975 \times 121 = 117.975 \implies \hat{U} = 5.50 + 0.975(5.60 - 5.50) = 5.5975$ (90% CI: `[5.40, 5.80]`).
- **Limitations:** Không áp dụng trực tiếp cho cỡ mẫu nhỏ `< 120`; kiểm định phân nhóm Harris-Boyd là mô-đun tùy chọn riêng.

---

### [CALC-017] Xác nhận & Thiết lập `LoB` và `LoD` (`CLSI EP17-A2`)
- **Calculation ID:** `CALC-017`
- **Tên phép tính:** Limit of Blank (`LoB`) & Limit of Detection (`LoD`) — Verification & Parametric Establishment
- **Mục đích:** Xác nhận công bố `LoB`/`LoD` của nhà sản xuất (phòng xét nghiệm) hoặc ước lượng tham số `LoB`, `SD_L`, $c_p$, `LoD`.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP17-A2` (2012, tái khẳng định 2017).
- **Input variables:** `mode` (`VERIFY` | `ESTABLISH_PARAMETRIC`), `blank_values[]`, `low_samples[{ sample_id, values[] }]`, `claimed_lob` (cho `VERIFY`), `alpha = 0.05`, `beta = 0.05`.
- **Formula:**
  - **Nhánh `VERIFY`:** $p_B = \frac{\#\{x \in \text{blank} : x \le \text{LoB}_{\text{claim}}\}}{N_B}$; $p_D = \frac{\#\{y \in \text{low} : y \ge \text{LoB}_{\text{claim}}\}}{N_D}$; đạt khi $p_B, p_D \ge p_{\min}(N, 0.05)$ (với $N=20$, ngưỡng chuẩn nhị thức `85%` tức `17/20`).
  - **Nhánh `ESTABLISH_PARAMETRIC`:**
    - $\text{LoB} = \bar{x}_B + z_{1-\alpha} \cdot s_B$ ($z_{0.95} = 1.645$)
    - $\text{SD}_L = \sqrt{\frac{\sum_{j=1}^{J}(n_j - 1)s_j^2}{\sum_{j=1}^{J}(n_j - 1)}}$, $\quad f = L - J$, $\quad c_p = \frac{z_{1-\beta}}{1 - \frac{1}{4f}}$, $\quad \text{LoD} = \text{LoB} + c_p \cdot \text{SD}_L$
- **Units:** Đơn vị nồng độ (`ng/mL`, `mIU/L`...).
- **Preconditions:** Giá trị đo thô chưa bị cắt về `0`/`<LoD`; tối thiểu `N = 20` cho xác nhận (`≥ 60` cho thiết lập).
- **Validation rules:** `N_B >= 20`, `L > J >= 1`, `s_B >= 0`, `SD_L > 0` (với nhánh thiết lập).
- **Calculation steps:** Phân nhánh theo `mode` → kiểm tra cỡ mẫu → tính tỷ lệ nhị thức hoặc tính `LoB`, `SD_L`, $f$, $c_p$, `LoD` → kiểm tra ràng buộc `LoD >= LoB`.
- **Expected output:** `{ mode, lob, lod, sd_l, df_f, c_p, blank_pass_rate, low_pass_rate, verdict }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(3)` hoặc theo `decimals`.
- **Boundary cases:** $f \le 1$ → không hợp lệ cho công thức $c_p$ (`422`); dữ liệu trắng lệch chuẩn rõ → `[TO-BE]` đề xuất chuyển nhánh phi tham số `EP17-A2`.
- **Error handling:** Thiếu `claimed_lob` khi `mode = VERIFY` → `422`; `SD_L == 0` khi `mode = ESTABLISH_PARAMETRIC` → `422 ZERO_LOW_SAMPLE_VARIANCE`.
- **Test vectors:**
  - **`TV-017a` (`VERIFY`):** `claimed_lob = 0.05`, `N_B = 20` có `18/20` (`90.0%`) `≤ 0.05`, `N_D = 20` có `19/20` (`95.0%`) `≥ 0.05` → cả hai `≥ 85%` (`17/20`) → **`LoB & LoD VERIFIED`**.
  - **`TV-017b` (`ESTABLISH_PARAMETRIC`):** `N_B = 60` ($\bar{x}_B = 0.020$, $s_B = 0.015$), `L = 60` qua `J = 4` mẫu thấp ($f = 56$, $\text{SD}_L = 0.025$), $\alpha = \beta = 0.05$.
    - *Cách tính & Expected:* $\text{LoB} = 0.020 + 1.645(0.015) = 0.044675$ (`0.045`); $c_p = \frac{1.645}{1 - 1/224} = 1.645 \times \frac{224}{223} = 1.652377$; $\text{LoD} = 0.044675 + 1.652377(0.025) = 0.085984$ (`0.086`).
- **Limitations:** Không dùng cho dữ liệu bị cắt (censored) bởi phần mềm máy phân tích; nhánh Probit cần đặc tả mở rộng sau khi chốt `Q-018`.

---

### [CALC-018] Đánh giá Giới hạn Định lượng `LoQ` theo Sai số Toàn phần & `CV%` (`CLSI EP17-A2`)
- **Calculation ID:** `CALC-018`
- **Tên phép tính:** Limit of Quantitation (`LoQ`) Accuracy Profile (`Westgard TE`, `RMS TE` & `CV%`)
- **Mục đích:** Đánh giá tại các mức nồng độ thấp xem sai số toàn phần hoặc độ chụm có đạt mục tiêu định lượng đặt trước hay không.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP17-A2` (2012, tái khẳng định 2017).
- **Input variables:** Tập mức thấp `levels[{ target_value, values[] }]`, `te_goal_pct` (hoặc `te_goal_abs` / `cv_goal_pct`), `te_model` (`WESTGARD_2SD` | `RMS` | `CV_ONLY`), `lod_value` (tùy chọn).
- **Formula:**
  - $\text{Bias} = \bar{x} - \text{TV}$, $\quad \text{CV\%} = \frac{s}{|\bar{x}|} \times 100$
  - $\text{TE}_{\text{Westgard}} = |\text{Bias}| + 2 \cdot s$; $\quad \text{TE}_{\text{RMS}} = \sqrt{\text{Bias}^2 + s^2}$; $\quad \text{TE\%} = \frac{\text{TE}}{|\text{TV}|}\times 100$
- **Units:** Đơn vị nồng độ & `%`.
- **Preconditions:** Mỗi mức có $N \ge 20$ (khuyến nghị `EP17-A2`: `≥ 40` phép đo qua nhiều ngày/lô cho thiết lập); có `TV` hợp lệ khi dùng mô hình `TE`.
- **Validation rules:** `len(values) >= 2`, `target_value > 0` (khi tính `TE%`), `goal > 0`.
- **Calculation steps:** Tính $\bar{x}, s, \text{CV\%}, \text{Bias}, \text{TE}_{\text{Westgard}}, \text{TE}_{\text{RMS}}$ cho từng mức → so sánh với mục tiêu → chọn nồng độ thấp nhất đạt mục tiêu và `≥ LoD`.
- **Expected output:** `{ level_evaluations[], verified_loq, verdict }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(3)` cho giá trị đo và `ROUND_HALF_UP(2)` cho `%`.
- **Boundary cases:** Mức đạt `TE` nhưng `< LoD` → nâng `LoQ = LoD` theo quy ước `LoQ ≥ LoD`.
- **Error handling:** Thiếu `target_value` cho mô hình `TE` → `422 MISSING_TARGET_VALUE`.
- **Test vectors (`TV-018`):** `TV = 0.500`, `N = 40`, $\bar{x} = 0.520$, $s = 0.030$, `te_goal_pct = 20.0%` (`±0.100`).
  - *Cách tính & Expected:* $\text{Bias} = +0.020$ (`+4.00%`); $\text{CV\%} = (0.030/0.520)\times 100 = 5.77\%$; $\text{TE}_{\text{Westgard}} = 0.020 + 2(0.030) = 0.080$ (`16.00% ≤ 20.0%`); $\text{TE}_{\text{RMS}} = \sqrt{0.0004 + 0.0009} = 0.036056$ (`7.21%`) → **`LoQ ACCEPTED` tại `0.500`**.
- **Limitations:** Phải quy định rõ trước mô hình `TE` (`Westgard` vs `RMS` vs `CV%`) trong đề cương xác nhận.

---

### [CALC-019] Hiệu năng Xét nghiệm Định tính Nhị phân, `Wilson Score 95% CI` & `Cohen's Kappa` (`CLSI EP12-Ed3`)
- **Calculation ID:** `CALC-019`
- **Tên phép tính:** Qualitative Binary Performance (`Sens/Spec` or `PPA/NPA/OPA`), Wilson Score CI & Cohen's Kappa
- **Mục đích:** Tính các chỉ số đồng thuận/độ chính xác chẩn đoán từ bảng chéo `2×2` kèm khoảng tin cậy Wilson Score 95% không bị suy biến ở biên `0%`/`100%`.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP12-Ed3` (2023); Wilson (1927), *JASA*; Cohen (1960).
- **Input variables:** `reference_type` (`CLINICAL_REFERENCE` | `COMPARATIVE_METHOD`), `a`, `b`, `c`, `d` (số nguyên không âm), `equivocal_count` (mặc định `0`), `alpha = 0.05` (`z = 1.96`), `prevalence` (tùy chọn).
- **Formula:**
  - $p_{\text{pos}} = \frac{a}{a+c}$, $\quad p_{\text{neg}} = \frac{d}{b+d}$, $\quad p_{\text{overall}} = \frac{a+d}{N}$ ($N = a+b+c+d$)
  - $\text{CI}_{\text{Wilson}}(\hat{p}, n) = \frac{\hat{p} + \frac{z^2}{2n} \pm z\sqrt{\frac{\hat{p}(1-\hat{p})}{n} + \frac{z^2}{4n^2}}}{1 + \frac{z^2}{n}}$
  - $p_o = \frac{a+d}{N}$, $\quad p_e = \frac{(a+b)(a+c) + (c+d)(b+d)}{N^2}$, $\quad \kappa = \frac{p_o - p_e}{1 - p_e}$
- **Units:** Tỷ lệ `%` (`0.0%..100.0%`), `κ` không đơn vị (`[-1, 1]`).
- **Preconditions:** Dữ liệu ẩn danh; phân biệt rõ `CLINICAL_REFERENCE` vs `COMPARATIVE_METHOD` trước khi gắn nhãn kết quả.
- **Validation rules:** `a, b, c, d >= 0`, `a + c > 0`, `b + d > 0`, `0 < alpha < 1`.
- **Calculation steps:** (1) Gắn tên chỉ số theo `reference_type`; (2) Tính `p_pos`, `p_neg`, `p_overall`; (3) Tính Wilson 95% CI cho từng tỷ lệ; (4) Tính `κ` (và `LR+`/`LR-`/`PPV`/`NPV` nếu phù hợp); (5) Ghi kèm `equivocal_count`.
- **Expected output:** `{ metric_labels, pos_metric, pos_ci95, neg_metric, neg_ci95, opa, opa_ci95, kappa, equivocal_count }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(1)` cho `%` (ví dụ `96.0%`) và `ROUND_HALF_UP(3)` cho `κ`.
- **Boundary cases:** $\hat{p} = 1.0$ (ví dụ `50/50`) → Wilson CI vẫn cho giới hạn dưới hợp lệ `< 100%` (khắc phục lỗi độ rộng bằng 0 của Wald); $p_e = 1 \implies \kappa = \text{null}$.
- **Error handling:** `a + c == 0` hoặc `b + d == 0` → `422 ZERO_CLASS_DENOMINATOR`.
- **Test vectors (`TV-019`):** `reference_type = COMPARATIVE_METHOD`, `a = 48, b = 2, c = 2, d = 48` (`N = 100`, `z = 1.96`).
  - *Cách tính & Expected:* `PPA = 48/50 = 96.0%`, `NPA = 48/50 = 96.0%`, `OPA = 96/100 = 96.0%`; Wilson CI cho `48/50`: tử tâm $0.96 + 3.8416/100 = 0.998416$, bán độ rộng $1.96\sqrt{0.000768 + 0.00038416} = 0.066529$, mẫu số $1.076832 \implies \text{CI}_{95\%} = [86.5\%,\ 98.9\%]$; $p_o = 0.96$, $p_e = 0.50 \implies \kappa = 0.920$.
- **Limitations:** Không suy diễn độ nhạy/đặc hiệu lâm sàng khi `reference_type = COMPARATIVE_METHOD`.

---

### [CALC-020] Phân tích Sai khác `Bland-Altman` (`CLSI EP09c`)
- **Calculation ID:** `CALC-020`
- **Tên phép tính:** Bland-Altman Absolute & Relative Difference Analysis (`Mean Bias`, `SD_d`, `95% LoA`)
- **Mục đích:** Trực quan hóa và định lượng sai khác giữa hai phương pháp theo nồng độ để kiểm tra tính hằng số hay tỷ lệ của độ chệch/phương sai.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP09c` (2018); Bland & Altman (1986), *Lancet*.
- **Input variables:** Cặp mảng `x[]`, `y[]` có cùng độ dài $N$ (khuyến nghị $N \ge 40$).
- **Formula:**
  - $d_i = y_i - x_i$; $\quad \%d_i = \frac{y_i - x_i}{x_i} \times 100$ (theo `EP09c` so với $X$ chuẩn, kèm tùy chọn mẫu số $\frac{x_i+y_i}{2}$)
  - $\bar{d} = \frac{1}{N}\sum d_i$, $\quad s_d = \sqrt{\frac{1}{N-1}\sum(d_i - \bar{d})^2}$, $\quad \text{LoA}_{95\%} = \bar{d} \pm 1.96 \cdot s_d$
- **Units:** Đơn vị đo & `%`.
- **Preconditions:** Các cặp $(x_i, y_i)$ đo trên cùng mẫu bệnh nhân ẩn danh (0 PII).
- **Validation rules:** `len(x) == len(y) >= 3`, mọi phần tử hữu hạn; cảnh báo `LOW_N_EP09_LT_40` nếu `N < 40`.
- **Calculation steps:** Tính $d_i, \%d_i$ từng cặp → tính $\bar{d}, s_d, \text{LoA}_{95\%}$ (tuyệt đối & `%`) → xuất tọa độ biểu đồ.
- **Expected output:** `{ n, mean_diff, sd_diff, loa_lower, loa_upper, mean_pct_diff, sd_pct_diff, points[], warnings[] }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(3)` cho tuyệt đối và `ROUND_HALF_UP(2)` cho `%`.
- **Boundary cases:** $x_i = 0$ → `%d_i = null` cho điểm đó và gắn cờ `ZERO_REF_VALUE_SKIPPED_PCT`; `N < 40` → tính bình thường kèm cờ cảnh báo.
- **Error handling:** `len(x) != len(y)` → `422 PAIR_LENGTH_MISMATCH`; `N < 3` → `422 INSUFFICIENT_PAIRS`.
- **Test vectors (`TV-020` — vector kiểm chứng số học tối giản `N = 5`, gắn cờ `LOW_N_EP09_LT_40`):** `X = [10.0, 20.0, 30.0, 40.0, 50.0]`, `Y = [10.2, 20.4, 30.3, 40.8, 50.8]`.
  - *Cách tính & Expected:* $d = [+0.20, +0.40, +0.30, +0.80, +0.80]$; $\bar{d} = +0.500$; $\sum(d_i-\bar{d})^2 = 0.32 \implies s_d = \sqrt{0.32/4} = 0.282843$ (`0.283`); $\text{LoA}_{95\%} = 0.500 \pm 1.96(0.282843) = [-0.054,\ +1.054]$; $\%\text{diff} = [+2.00\%, +2.00\%, +1.00\%, +2.00\%, +1.60\%] \implies \text{mean}\% = +1.72\%$.
- **Limitations:** `LoA` giả định sai khác phân bố gần chuẩn và phương sai không đổi theo nồng độ; khi phương sai tăng theo nồng độ cần ưu tiên biểu đồ `%d_i`.

---

### [CALC-021] Hồi quy `Passing-Bablok` & Ước lượng `Bias` tại Ngưỡng Quyết định Y khoa (`CLSI EP09c`)
- **Calculation ID:** `CALC-021`
- **Tên phép tính:** Passing-Bablok Non-Parametric Regression (kèm nhánh Deming) & Medical Decision Level Bias (`X_c`)
- **Mục đích:** Ước lượng hệ số góc, tung độ gốc không chịu ảnh hưởng mạnh từ ngoại lai và sai số trên cả 2 trục, từ đó tính `Bias` dự đoán tại các ngưỡng quyết định lâm sàng $X_c$.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP09c` (2018); Passing & Bablok (1983).
- **Input variables:** Cặp `x[]`, `y[]`, `mdl_levels[]` ($X_c$), `allowable_bias_pct` (hoặc `abs`), `method` (`PASSING_BABLOK` | `DEMING` | `WEIGHTED_DEMING`), `lambda_ratio` (mặc định `1.0` cho Deming).
- **Formula (`PASSING_BABLOK`):**
  - Với mọi cặp $1 \le i < j \le N$ (loại cặp có $x_i = x_j \land y_i = y_j$ và cặp có $S_{ij} = -1$): $S_{ij} = \frac{y_j - y_i}{x_j - x_i}$ (gán $+\infty$ nếu $x_i = x_j, y_j > y_i$; $-\infty$ nếu $x_i = x_j, y_j < y_i$)
  - Đếm $K = \#\{S_{ij} < -1\}$; sắp xếp $M$ hệ số góc tăng dần; ước lượng hệ số góc dịch vị trí $K$: $\hat{b} = \text{median}_{\text{shifted}}(S, K)$
  - Ước lượng tung độ gốc: $\hat{a} = \text{median}_i(y_i - \hat{b} x_i)$
  - Tại ngưỡng $X_c$: $\hat{B}(X_c) = (\hat{a} + \hat{b} X_c) - X_c$; $\quad \%\hat{B}(X_c) = \frac{\hat{B}(X_c)}{X_c} \times 100$
- **Units:** `slope` không đơn vị; `intercept`, $\hat{B}(X_c)$ theo đơn vị đo; `%\hat{B}` theo `%`.
- **Preconditions:** $X$ và $Y$ có tương quan dương mạnh (tuyến tính, kiểm tra thêm Cusum).
- **Validation rules:** `len(x) == len(y) >= 5` (khuyến nghị thực tế `N ≥ 40` có cảnh báo `LOW_N_EP09_LT_40`), $X_c > 0$.
- **Calculation steps:** (1) Tính tất cả $S_{ij}$ hợp lệ; (2) Xác định $K$ và trung vị dịch $\hat{b}$; (3) Tính $\hat{a}$ và khoảng tin cậy 95% (Passing-Bablok hoặc Bootstrap seed cố định); (4) Tính $\hat{B}(X_c)$ và đối chiếu `allowable_bias`.
- **Expected output:** `{ slope, slope_ci95, intercept, intercept_ci95, cusum_p, mdl_bias[{ x_c, bias_abs, bias_pct, ci95, pass }], warnings[] }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(4)` cho `slope`, `ROUND_HALF_UP(3)` cho `intercept`/`bias_abs`, `ROUND_HALF_UP(2)` cho `%`.
- **Boundary cases:** Tập dữ liệu có nhiều giá trị trùng lặp (ties) → số cặp hợp lệ giảm, gắn cờ `TIES_REDUCED_EFFECTIVE_PAIRS`.
- **Error handling:** Mọi $x_i$ giống hệt nhau hoặc không tồn tại cặp hợp lệ → `422 DEGENERATE_REGRESSION_INPUT`.
- **Test vectors (`TV-021` — kiểm chứng số học tối giản `N = 5`):** Cùng 5 cặp `X = [10, 20, 30, 40, 50]`, `Y = [10.2, 20.4, 30.3, 40.8, 50.8]`, $X_c = 20.0$, `allowable_bias_pct = 3.0%`.
  - *Cách tính & Expected:* 10 hệ số góc đôi sắp xếp (với $K = 0$): `[0.9900, 1.0000, 1.0050, 1.0133, 1.0150, 1.0200, 1.0200, 1.0200, 1.0250, 1.0500]` → $\hat{b} = (1.0150 + 1.0200)/2 = 1.0175$; các $a_i = y_i - 1.0175 x_i = [+0.025, +0.050, -0.225, +0.100, -0.075]$ → sắp xếp `[-0.225, -0.075, +0.025, +0.050, +0.100]` → $\hat{a} = +0.0250$; tại $X_c = 20.0$: $\hat{Y} = 20.3750$, $\hat{B}(20.0) = +0.3750$ (`+1.88% ≤ 3.0%` → **`PASS`**, kèm cờ `LOW_N_EP09_LT_40`).
- **Limitations:** Chi phí tính $O(N^2)$ nhưng rất nhanh với cỡ mẫu lâm sàng ($N \le 500$); cần chốt nhánh mặc định Passing-Bablok vs Weighted Deming & seed Bootstrap ở `Q-018`.

---

### [CALC-022] Đánh giá Thay đổi Lô Thuốc thử & Độ Trôi Tích lũy Đa lô (`CLSI EP26-Ed2`)
- **Calculation ID:** `CALC-022`
- **Tên phép tính:** Reagent Lot-to-Lot Difference Evaluation (`d̄` vs `RL`) & Cumulative Lot Drift Tracker
- **Mục đích:** Đánh giá sự chấp nhận của lô thuốc thử mới trên mẫu bệnh nhân ẩn danh so với giới hạn bác bỏ `RL` và phát hiện trôi tích lũy qua nhiều lần đổi lô liên tiếp.
- **Nguồn khoa học:** `[STANDARD]` `CLSI EP26-Ed2` (2022).
- **Input variables:** Cặp `x_current[]`, `y_candidate[]` theo từng mức nồng độ, `cd` (Critical Difference), `rl` (Rejection Limit), `mode` (`ABSOLUTE` | `PERCENT`), `prior_lot_drifts[]` (lịch sử $\bar{d}$ các đợt đổi lô trước).
- **Formula:**
  - $d_i = y_i - x_i$ (hoặc $\%d_i = \frac{y_i - x_i}{x_i} \times 100$)
  - $\bar{d} = \frac{1}{N}\sum_{i=1}^{N} d_i$, $\quad s_d = \sqrt{\frac{1}{N-1}\sum_{i=1}^{N}(d_i - \bar{d})^2}$
  - $\text{Drift}_{\text{cum}} = \sum_{m=1}^{M-1} \bar{d}_m + \bar{d}_{\text{current}}$
- **Units:** Đơn vị đo hoặc `%` (đồng nhất giữa `d̄`, `RL`, `CD`).
- **Preconditions:** Mẫu bệnh nhân ẩn danh (0 PII, không dùng mẫu QC); `RL` được xác định từ `CD`, $s_r$, $s_{WL}$, $(\alpha, \beta)$ và cỡ mẫu $N$.
- **Validation rules:** `len(x_current) == len(y_candidate) >= 3`, `cd > 0`, `0 < rl <= cd`.
- **Calculation steps:** (1) Tính $d_i$ từng cặp mẫu; (2) Tính $\bar{d}$ và $s_d$; (3) So sánh $|\bar{d}| \le \text{RL}$ cho đợt hiện tại; (4) Cộng dồn vào $\text{Drift}_{\text{cum}}$ và so sánh $|\text{Drift}_{\text{cum}}| \ge \text{CD}$ để bật cảnh báo trôi tích lũy.
- **Expected output:** `{ n, diffs[], mean_diff, sd_diff, lot_accepted, cumulative_drift, cumulative_drift_alert }`.
- **Rounding rules:** `float64`; hiển thị `ROUND_HALF_UP(3)` cho tuyệt đối và `ROUND_HALF_UP(2)` cho `%`.
- **Boundary cases:** $|\bar{d}| == \text{RL}$ → `lot_accepted = true`; $|\text{Drift}_{\text{cum}}| == \text{CD}$ → bật `cumulative_drift_alert = true`.
- **Error handling:** `x_current[i] == 0` khi `mode = PERCENT` → `422 ZERO_CURRENT_LOT_VALUE`; `rl > cd` → `422 INVALID_REJECTION_LIMIT`.
- **Test vectors (`TV-022`):** `mode = ABSOLUTE`, `CD = 4.00`, `RL = 2.60`, 6 cặp mẫu `(98.0, 99.5)`, `(100.0, 101.0)`, `(102.0, 103.5)`, `(99.0, 100.2)`, `(101.0, 102.8)`, `(100.0, 102.0)`, lịch sử 2 lần đổi lô trước `prior_lot_drifts = [+1.10, +1.40]`.
  - *Cách tính & Expected:* $d = [+1.5, +1.0, +1.5, +1.2, +1.8, +2.0] \implies \bar{d} = 9.0/6 = +1.500$; $s_d = \sqrt{0.68/5} = 0.3688$; `|1.500| ≤ 2.60` → **`lot_accepted = true`**; tuy nhiên $\text{Drift}_{\text{cum}} = 1.10 + 1.40 + 1.50 = +4.00 \ge \text{CD} = 4.00$ → **`cumulative_drift_alert = true`**.
- **Limitations:** Không thay thế hiệu chuẩn lại khi phát hiện trôi tích lũy; cần chốt công thức nội sinh tự động tính `RL` và phạm vi tách/gộp `CLSI EP31-Ed2` tại `Q-018`.
