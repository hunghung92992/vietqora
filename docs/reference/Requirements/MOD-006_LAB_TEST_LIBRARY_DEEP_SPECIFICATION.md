# MOD-006 DEEP SPECIFICATION — Đặc tả Chuyên sâu Thư viện Xét nghiệm (`Clinical Laboratory Test Library`)

- **Mã phân hệ:** `MOD-006` — **Thư viện xét nghiệm (`#xetnghiem`)**
- **Phiên bản:** `RL-021` (`2026-11-27`) | **Chiến lược:** `CLEAN-ROOM INDEPENDENT RECONSTRUCTION` (`ZERO-CODE / DOCUMENTATION-FIRST`, `0` tương tác Production).
- **Trạng thái nền tảng `AS-IS` (`RL-017` — bảo toàn nguyên vẹn):** `PARTIAL` (`3/3` loại màn hình `OBSERVED`: `SCR-018` trang chủ 6 chuyên ngành, `SCR-019` danh sách 20 nhóm `Hóa sinh`, `SCR-020` chi tiết `Glucose` 7 khối; `2/2` `UI` `OBSERVED`; `3/4` `FEAT` `OBSERVED`, `0` `VERIFIED`, `1/4` `ACCESS_RESTRICTED` `FEAT-050` tìm kiếm & 5 chuyên ngành ngoài Hóa sinh; `WF-006`; `BR-014`; `ENT-011`; `EV-001`, `EV-006`).

> **Nguyên tắc Clean-Room (`RL-021` Mục V & VI):**
> - **Không sao chép văn bản biên soạn của `778` bài xét nghiệm trên XN360.**
> - Bảo toàn ranh giới `AS-IS`: chỉ mới quan sát `1/6` chuyên ngành (`Hóa sinh`) và `1/778` xét nghiệm (`Glucose`); cấu trúc chi tiết của 5 chuyên ngành còn lại và hành vi ô tìm kiếm `Tìm xét nghiệm` giữ **`ACCESS_RESTRICTED` / `UNKNOWN`**.

---

## 1. Cấu trúc Danh mục (`Catalog Hierarchy`)

- **Phân cấp 4 tầng chuẩn hóa (`TO-BE` — mở rộng từ 3 tầng quan sát trên `EV-006`):**
  1. **Tầng 1 — Chuyên ngành (`Specialty`):** 6 chuyên ngành cốt lõi (`Hóa sinh`, `Huyết học`, `Miễn dịch`, `Vi sinh`, `Sinh học phân tử`, `Giải phẫu bệnh`).
  2. **Tầng 2 — Nhóm Bệnh học / Hệ Cơ quan (`Clinical Group`):** Ví dụ `Hóa sinh` có 20 nhóm (`Đái tháo đường`, `Lipid`, `Gan, mật`, `Thận/nước tiểu`, `Tim mạch`, `Tuyến giáp`, `Điện giải, khí máu`...). Hỗ trợ gắn đa nhóm (`many-to-many`) cho xét nghiệm giao thoa nhiều chuyên khoa (cải tiến so với cây đơn `AS-IS`).
  3. **Tầng 3 — Hồ sơ Xét nghiệm (`LabTestProfile`):** Định danh bằng `slug`, tên chuẩn tiếng Việt, tên tiếng Anh chuẩn quốc tế, mã chuẩn hóa **`LOINC`** (tùy chọn đa mã theo loại mẫu/phương pháp), danh sách viết tắt/từ đồng nghĩa (`GLU`, `FPG`, `Đường huyết lúc đói`).
  4. **Tầng 4 — Các Khối Tri thức Chuyên môn có Cấu trúc (`Structured Clinical Blocks`):** Cho phép truy vấn, lọc, so sánh và liên kết chéo thay vì văn bản thuần tĩnh.

---

## 2. Phân loại Xét nghiệm (`Test Classification`)

| Chiều phân loại | Giá trị chuẩn hóa (`TO-BE`) | Ghi chú chuyên môn |
| --- | --- | --- |
| **Theo Chuyên ngành (`6` nhóm `OBSERVED` tên ở `EV-006`)** | `Hóa sinh`, `Huyết học`, `Miễn dịch`, `Vi sinh`, `Sinh học phân tử`, `Giải phẫu bệnh` | Phân biệt rõ cấu trúc hiển thị chuyên biệt cho nhóm định lượng (`Hóa sinh`/`Miễn dịch`/`Huyết học`) và nhóm định danh/mô tả (`Vi sinh`/`SHPT`/`GPB`). |
| **Theo Bản chất Kết quả (`result_scale`)** | `QUANTITATIVE` (định lượng), `SEMI_QUANTITATIVE` (bán định lượng: `1+`..`4+`, hiệu giá), `QUALITATIVE_BINARY` (âm/dương), `NOMINAL_NARRATIVE` (định danh vi khuẩn, mô bệnh học) | Quy định tự động khối nào bắt buộc hiển thị (ví dụ `Đơn vị` & `Quy đổi đơn vị` chỉ bật cho `QUANTITATIVE`). |
| **Theo Mức độ Khẩn cấp / Lâm sàng** | `ROUTINE`, `STAT` (cấp cứu), `POCT` (tại chỗ), `SPECIALIZED` (chuyên sâu/gửi ngoài) | Gắn cờ liên kết sang quy trình `POCT` (`MOD-004`) hoặc cảnh báo `STAT`. |

---

## 3. Thông tin Xét nghiệm (`Structured Test Profile Fields`)

Đối chiếu `7` khối quan sát trên `Glucose` (`EV-006`) và mở rộng đầy đủ cho `TO-BE` (`API-020`):
1. **Tổng quan & Định danh:** Tên chuẩn, `Tên khác` / từ đồng nghĩa, mã `LOINC` (`[TO-BE]`), chuyên ngành, nhóm bệnh học, bản chất kết quả, tóm tắt lâm sàng.
2. **Loại mẫu & Điều kiện Tiền phân tích** *(chi tiết Mục 4 & 8)*.
3. **Phương pháp & Nguyên lý Phân tích** *(chi tiết Mục 5)*.
4. **Đơn vị & Bộ Quy đổi Đơn vị Tương tác** *(chi tiết Mục 6)*.
5. **Khoảng Tham chiếu** *(chi tiết Mục 7)* & **Giới hạn Quyết định Lâm sàng (`Clinical Decision Limits` — ví dụ tiêu chuẩn ADA/WHO cho đái tháo đường)**.
6. **Giá trị Cảnh báo (`Critical / Panic Values`) & Điều kiện Hậu phân tích** *(chi tiết Mục 9)*.
7. **Yếu tố Ảnh hưởng & Nhiễu Phân tích** (thuốc, sinh lý, huyết tán/vàng da/đục — `HIL`, nhiễu biotin `BR-015`, kháng thể dị ái).
8. **Ý nghĩa Lâm sàng** (tăng trong / giảm trong / phân biệt theo từng loại dịch cơ thể).
9. **Nguồn Tham khảo & Lịch sử Rà soát (`[TO-BE]` cải tiến):** Khắc phục việc `EV-006` không có khối tài liệu tham khảo riêng trên trang chi tiết.

---

## 4. Loại Mẫu (`Specimen Specifications`)

- **Ma trận mẫu chuẩn hóa (`specimen_matrix`):** Huyết thanh (`Serum`), Huyết tương (`Plasma` — ghi rõ chống đông `NaF/Oxalate`, `Li-Heparin`, `K2/K3-EDTA`, `Na-Citrate 3.2%`), Máu toàn phần, Nước tiểu (ngẫu nhiên / 24 giờ / giữa dòng), Dịch não tủy (`CSF`), Dịch màng phổi/bụng/khớp, Phân, Đờm, Phết tế bào, Mô sinh thiết cố định formalin.
- **Thuộc tính cấu trúc mỗi loại mẫu (`TO-BE`):** Mã ống nghiệm màu chuẩn, thể tích tối thiểu (người lớn & nhi khoa), điều kiện bảo quản (`Nhiệt độ phòng 18–25°C`, `2–8°C`, `-20°C`), thời gian ổn định tối đa trước và sau ly tâm.

---

## 5. Phương pháp Phân tích (`Analytical Methods & Principles`)

- Phân loại theo nhóm nguyên lý phổ biến (`[PRACTICE]`):
  - *Hóa sinh:* Đo quang enzym (`Hexokinase`, `GOD-POD`, động học UV `340 nm`), Điện cực chọn lọc ion (`ISE` trực tiếp/gián tiếp), Đo độ đục miễn dịch (`Immunoturbidimetry`), Sắc ký lỏng ghép khối phổ (`LC-MS/MS`).
  - *Huyết học:* Đếm trở kháng điện (`Impedance`), Quang học dòng chảy (`Flow Cytometry`), Đông máu quang học/cơ học, Kính hiển vi hình thái.
  - *Miễn dịch:* Hóa phát quang điện (`ECLIA`), Hóa phát quang (`CLIA`/`CMIA` — bắt cặp sandwich vs cạnh tranh), `ELISA`.
  - *Vi sinh / SHPT / GPB:* Nuôi cấy phân lập & kháng sinh đồ, `MALDI-TOF MS`, `Real-time PCR` / `RT-PCR`, Giải trình tự (`NGS`), Nhuộm `H&E` & Hóa mô miễn dịch (`IHC`).
- Ghi nhận rõ đặc thù khác biệt kết quả giữa các phương pháp (ví dụ: không so sánh trực tiếp giá trị giữa các phương pháp miễn dịch chưa chuẩn hóa chung).

---

## 6. Đơn vị & Quy đổi Đơn vị (`Units & Interactive Conversion` — `[TO-BE]` Cải tiến)

- Hỗ trợ song song hai hệ đơn vị chính: **Hệ SI** (`mmol/L`, `µmol/L`, `g/L`, `mIU/L`, `pmol/L`) và **Hệ Quy ước (`Conventional`)** (`mg/dL`, `g/dL`, `ng/dL`, `µg/dL`).
- **Tiện ích quy đổi đơn vị tương tác (`TO-BE` — khắc phục giới hạn tĩnh ở `EV-006`):**
  - Công thức chuẩn hóa: $\text{Value}_{\text{SI}} = \text{Value}_{\text{Conv}} \times f_{\text{conv}}$ (ví dụ Glucose: $f = 0.0555$ từ `mg/dL` sang `mmol/L`, hoặc chia `18.018`; Cholesterol: $f = 0.02586$; Creatinine: $f = 88.42$).
  - Mọi hệ số quy đổi phải lưu kèm nguồn hóa học (khối lượng mol chuẩn `IUPAC`), chỉ bật cho xét nghiệm `QUANTITATIVE` có khối lượng phân tử xác định (không quy đổi mù cho enzym đo bằng hoạt độ `U/L` phụ thuộc phương pháp hay hormon có đơn vị quốc tế `IU/L`).

---

## 7. Khoảng Tham chiếu (`Reference Intervals`)

- **Cấu trúc bảng phân tầng (`TO-BE`):** Phân tách theo `Đối tượng / Nhóm tuổi` (sơ sinh, trẻ em, người lớn, người cao tuổi), `Giới tính`, `Thai kỳ / Chu kỳ sinh lý`, `Loại mẫu`, `Phương pháp`, `Giới hạn dưới`, `Giới hạn trên`, `Đơn vị SI` & `Đơn vị quy ước`.
- **Quy tắc Miễn trừ Bắt buộc (`BR-014` `[OBSERVED | EV-006]` & `[STANDARD]` `ISO 15189:2022` `7.3.1` / `CLSI EP28-A3c`):** Mọi bảng khoảng tham chiếu trong thư viện phải gắn nhãn công khai: *"Chỉ mang tính tham khảo; mỗi phòng xét nghiệm bắt buộc xác nhận lại khoảng tham chiếu phù hợp với quần thể bệnh nhân và phương pháp thực tế theo `CLSI EP28-A3c`"* — kèm nút liên kết nhanh sang công cụ `CLSI EP28` (`MOD-002`).

---

## 8. Điều kiện Tiền phân tích (`Pre-Analytical Conditions`)

- **Chuẩn bị người bệnh:** Thời gian nhịn ăn (ví dụ `8–12 giờ` cho Glucose/Lipid lúc đói), tư thế lấy máu (nằm/ngồi), thời điểm trong ngày (nhịp sinh học cho Cortisol/ACTH/Sắt), kiêng thuốc/thực phẩm chức năng (ví dụ ngừng biotin liều cao `> 5 mg/ngày` tối thiểu `≥ 8 giờ` trước lấy mẫu miễn dịch dùng streptavidin-biotin, `BR-015`).
- **Lấy & vận chuyển mẫu:** Thời gian garô (`< 1 phút`), thứ tự ống lấy máu (`Order of Draw`), tốc độ ly tâm & thời gian tách huyết thanh/huyết tương khỏi tế bào (ví dụ Glucose giảm `~5–7%/giờ` nếu không tách tế bào hoặc không dùng ống NaF).
- **Tiêu chí từ chối mẫu & Chỉ số nhiễu `HIL`:** Ngưỡng huyết tán (`Hemolysis`), vàng da (`Icterus`), đục huyết thanh (`Lipemia`), mẫu đông cục ở ống chống đông, sai tỷ lệ máu/chống đông (đặc biệt ống Citrate 9:1 đông máu), thiếu định danh mẫu.

---

## 9. Điều kiện Hậu phân tích (`Post-Analytical Conditions`)

- **Giá trị cảnh báo / Nguy kịch (`Critical / Panic Values`):** Bảng phân tầng `Đối tượng | Ngưỡng Thấp | Ngưỡng Cao | Đơn vị` + quy trình báo động khẩn cho bác sĩ lâm sàng (gọi trực tiếp, xác nhận đọc lại `read-back`, ghi nhận thời gian và người tiếp nhận). **Gắn miễn trừ bắt buộc (`BR-014`):** danh mục giá trị cảnh báo chính thức do từng bệnh viện tự ban hành sau khi thống nhất giữa khoa Xét nghiệm và lâm sàng.
- **Kiểm tra hợp lý kết quả (`Verification & Delta-Check`):** Đối chiếu với kết quả trước đó của người bệnh (`Delta-check`), đối chiếu sinh lý giữa các xét nghiệm liên quan (ví dụ `AST`/`ALT`, `Na`/`Cl`, `TSH`/`FT4`), xét nghiệm phản xạ (`Reflex testing` — ví dụ kiểm tra lại nếu nghi hook effect/biotin).
- **Thời gian trả kết quả (`TAT`) & Lưu mẫu sau xét nghiệm:** Khung tham khảo `TAT` thường quy vs cấp cứu và thời hạn bảo quản mẫu cho phép làm thêm xét nghiệm (`add-on testing`) mà chất phân tích vẫn ổn định.

---

## 10. Nguồn Dữ liệu (`Authoritative Clean-Room Data Sources`)

- **Việt Nam (Pháp quy & Chuyên môn công khai):** Quyết định hướng dẫn quy trình kỹ thuật chuyên ngành Hóa sinh, Huyết học – Truyền máu, Vi sinh, Miễn dịch, Giải phẫu bệnh của **Bộ Y tế Việt Nam** (nguồn công khai chính phủ).
- **Quốc tế (Chuẩn mực học thuật & cơ sở dữ liệu mở):** `LOINC` (Regenstrief Institute — mã chuẩn mở miễn phí có ghi công), `EFLM Biological Variation Database` (công khai), `CLSI` (metadata/phương pháp luận chuẩn), `WHO` (hướng dẫn xét nghiệm & ngưỡng chẩn đoán), `ADA`/`ESC`/`KDIGO` (ngưỡng quyết định lâm sàng công khai), giáo trình chuẩn (*Tietz Textbook of Clinical Chemistry*, *Henry's Clinical Diagnosis* — chỉ trích dẫn khoa học, không sao chép văn bản bản quyền).
- **Quy tắc truy vết nguồn (`TO-BE`):** Mọi số liệu khoảng tham chiếu, ngưỡng quyết định lâm sàng và hệ số quy đổi đơn vị trong CSDL `kb_lab_tests` bắt buộc gắn ít nhất `1` bản ghi `source_citations[]` gồm tên tài liệu, năm xuất bản và URL/DOI công khai (nếu có).

---

## 11. Quy tắc Quản lý và Cập nhật (`Governance, Search & Editorial Rules` — `TO-BE`)

- **Quy trình biên tập & kiểm duyệt (`Editorial Workflow`):** `Draft` → `ClinicalPeerReview` (bác sĩ/cử nhân xét nghiệm phản biện độc lập) → `Published` → `UnderRevision` → `Archived`. Không cho phép xuất bản trực tiếp bỏ qua bước kiểm duyệt nguồn.
- **Chu kỳ rà soát & Lưu vết:** Hiển thị rõ `last_reviewed_date`, `next_review_due_date` (khuyến nghị chu kỳ `12 tháng` hoặc ngay khi Bộ Y tế/hiệp hội quốc tế cập nhật hướng dẫn lâm sàng) và `changelog` rút gọn các thay đổi ngưỡng quyết định.
- **Tìm kiếm & Hiệu năng (`API-020`):** Hỗ trợ tìm kiếm toàn văn tiếng Việt **không dấu**, khớp tiền tố/từ đồng nghĩa/viết tắt/mã `LOINC` (ví dụ gõ `duong huyet`, `glu`, `fpg` đều trả về `Glucose`), kết hợp lọc theo chuyên ngành, nhóm bệnh học, loại mẫu và phân trang chuẩn (`page`, `limit`).
- **Điểm `UNKNOWN` bảo lưu (`AS-IS`):** Cấu trúc chi tiết thực tế của 5 chuyên ngành ngoài `Hóa sinh` (`Huyết học`, `Miễn dịch`, `Vi sinh`, `SHPT`, `GPB`) và thuật toán tìm kiếm thực tế của ô `Tìm xét nghiệm` (`FEAT-050`) trên XN360 giữ nguyên **`ACCESS_RESTRICTED` / `UNKNOWN`**.
