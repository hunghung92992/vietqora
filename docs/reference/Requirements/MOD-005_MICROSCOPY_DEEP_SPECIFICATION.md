# MOD-005 DEEP SPECIFICATION — Đặc tả Chuyên sâu Phân hệ Tiêu bản Kính hiển vi (`Microscopy Atlas & Practice`)

- **Mã phân hệ:** `MOD-005` — **Tiêu bản (`#tieuban`)**
- **Phiên bản:** `RL-021` (`2026-11-27`) | **Chiến lược:** `CLEAN-ROOM INDEPENDENT RECONSTRUCTION` (`ZERO-CODE / DOCUMENTATION-FIRST`, `0` tương tác Production).
- **Trạng thái nền tảng `AS-IS` (`RL-017` — bảo toàn nguyên vẹn):** `PARTIAL` (`2/6` `SCR` `OBSERVED`: `SCR-015` lưới `Huyết học`, `SCR-016` chi tiết `Bạch cầu trung tính`; `4/6` `SCR` `ACCESS_RESTRICTED`: `SCR-017` `Luyện đọc tế bào` / `WF-010`, `SCR-037` `Vi khuẩn`, `SCR-038` `Cặn nước tiểu`, `SCR-039` `Kí sinh trùng`; `4/5` `UI` `OBSERVED`; `4/6` `FEAT` `OBSERVED`, `0` `VERIFIED`, `2/6` `ACCESS_RESTRICTED`; `EV-001`, `EV-005`, `EV-011`).

> **Nguyên tắc Chống Suy diễn Giao diện (`RL-021` Mục IV):**
> - **Tuyệt đối không suy diễn nội dung hay giao diện chưa quan sát được trên XN360** đối với 3 chuyên ngành chưa mở (`SCR-037`–`039`) và chế độ `Luyện đọc tế bào` (`SCR-017` / `WF-010`).
> - Mọi đặc tả chuyên môn dưới đây xây dựng **độc lập (Clean-Room)** từ tài liệu chuẩn mực công khai (`ICSH`, `CLSI H20-A2`, `CLSI GP16-A3`/`PRE05`, `WHO Basic Laboratory Procedures in Clinical Bacteriology & Parasitology`) và bộ ảnh mã nguồn mở có giấy phép **`CC BY 4.0`** (Matek et al., TCIA 2021; Acevedo et al., 2020).

---

## 1. Phân loại Tiêu bản (`Specimen & Slide Taxonomy`)

Mỗi tiêu bản trong mô hình Clean-Room `TO-BE` được định danh đa chiều (khắc phục giới hạn không có bộ lọc/tìm kiếm ở `AS-IS` `EV-005`):
- **Chuyên ngành (`specialty_code`):** `HEMATOLOGY`, `BACTERIOLOGY`, `URINALYSIS`, `PARASITOLOGY`.
- **Loại bệnh phẩm (`specimen_type`):** Máu ngoại vi, tủy xương, đờm, dịch não tủy, nước tiểu lắng cặn, phân, dịch phết sinh dục/vết thương.
- **Phương pháp nhuộm (`stain_method`):** `May-Grünwald-Giemsa (MGG)` / `Wright-Giemsa`, `Gram`, `Ziehl-Neelsen` (AFB), `Soi tươi (Wet Mount)`, `Lugol Iodine`, `Sternheimer-Malbin` (cặn nước tiểu), `Kato-Katz` / `Giemsa ký sinh trùng sốt rét`.
- **Độ phóng đại / Vật kính (`objective`):** `10×` (khô — sàng lọc tổng quan), `40×` (khô/dầu — cặn nước tiểu, trứng KST, tế bào), `100×` (dầu soi kính — hình thái bạch cầu, vi khuẩn Gram/AFB, ký sinh trùng máu).
- **Nhãn đối tượng đích (`target_entity`):** Phân cấp theo dòng/nhóm sinh học (`class_group` → `target_name` → `synonyms` → `differential_lookalikes`).
- **Metadata Bản quyền & Anti-PII Bắt buộc (`BR-013`, `TO-BE`):** `license_code` (`CC BY 4.0` / `CC0` / `INTERNAL_OWNED`), `source_citation`, `dataset_doi_or_url`, `pii_scrubbed_verified = true` (loại bỏ mọi nhãn viết tay chứa tên/mã bệnh nhân trên lam kính và xóa toàn bộ EXIF metadata trước khi lưu).

---

## 2. Danh mục Chuyên ngành (`Specialty Catalog`)

| Chuyên ngành | Hiện trạng `AS-IS` (`EV-005`) | Phân nhóm Hình thái học Chuẩn (`TO-BE` — Nguồn Chuyên môn Công khai) |
| --- | --- | --- |
| **1. Huyết học (`Huyết học`)** | `OBSERVED`: `234` tiêu bản, `20` đối tượng chia `4` nhóm (`Dòng bạch cầu` 11, `Dòng hồng cầu` 2, `Tiểu cầu` 1, `Tế bào non & bất thường` 6); mẫu chi tiết `Bạch cầu trung tính` (15 ảnh `CC BY 4.0`). | Theo **`ICSH` (2015)** & **`CLSI H20-A2`**: Bạch cầu trưởng thành (Neutrophil, Band, Lymphocyte, Monocyte, Eosinophil, Basophil), Hồng cầu (hình thái & thể vùi: mảnh vỡ, bia bắn, hình cầu, Howell-Jolly), Tiểu cầu (cụm, khổng lồ), Tế bào non & bệnh lý (Blast, Promyelocyte, Myelocyte, Metamyelocyte, Normoblast, Atypical lymphocyte). |
| **2. Vi khuẩn (`Vi khuẩn`)** | `ACCESS_RESTRICTED` (`SCR-037`, chỉ quan sát số đếm `164` tiêu bản; cấu trúc bên trong `UNKNOWN`). | `[TO-BE]` Theo `WHO Manual` & thực hành Vi sinh lâm sàng: Cầu khuẩn Gram dương (chùm *Staphylococcus*, chuỗi *Streptococcus*, song cầu *Pneumococcus*), Cầu khuẩn Gram âm (*Neisseria*), Trực khuẩn Gram âm/dương, Trực khuẩn kháng cồn-acid (`AFB` Ziehl-Neelsen), Nấm men/sợi nấm. |
| **3. Cặn nước tiểu (`Cặn nước tiểu`)** | `ACCESS_RESTRICTED` (`SCR-038`, chỉ quan sát số đếm `93` tiêu bản; cấu trúc bên trong `UNKNOWN`). | `[TO-BE]` Theo `CLSI GP16-A3`/`PRE05` & `EFLM European Urinalysis Guidelines`: Tế bào (Hồng cầu nguyên vẹn/biến dạng, Bạch cầu, Biểu mô vảy/chuyển tiếp/ống thận), Trụ niệu (trong, hạt, hồng cầu, bạch cầu, sáp, mỡ), Tinh thể (Canxi oxalat, Acid uric, Triple phosphate, Cystine), Vi sinh vật & ngoại vật (nhiễu). |
| **4. Kí sinh trùng (`Kí sinh trùng`)** | `ACCESS_RESTRICTED` (`SCR-039`, chỉ quan sát số đếm `239` tiêu bản; cấu trúc bên trong `UNKNOWN`). | `[TO-BE]` Theo `WHO Bench Aids`: Ký sinh trùng đường ruột (trứng/ấu trùng giun sán, thể hoạt động/bào nang đơn bào như *Entamoeba*, *Giardia*), Ký sinh trùng máu (*Plasmodium falciparum*, *P. vivax*, vi ấu trùng giun chỉ). |

---

## 3. Quy trình Chuẩn bị Tiêu bản (`Slide Preparation Workflow` — Tài liệu Chuyên môn Tham khảo `[PRACTICE]`)

*(Cung cấp dưới dạng khối kiến thức tham khảo đi kèm từng chuyên ngành trong `TO-BE`, không thay thế SOP nội bộ phòng xét nghiệm)*:
1. **Tiền xử lý & Kéo lam / Làm tiêu bản:**
   - *Huyết học:* Kéo lam máu mỏng có đuôi mịn đều (vùng đọc đơn lớp `monolayer`), để khô tự nhiên trước khi cố định methanol.
   - *Vi khuẩn:* Dàn mỏng bệnh phẩm/khuẩn lạc, cố định nhiệt nhẹ hoặc methanol tránh biến dạng hình thái.
   - *Cặn nước tiểu:* Ly tâm chuẩn hóa (ví dụ `400 g × 5 phút`, giữ thể tích cặn chuẩn), tránh ly tâm quá mạnh gây vỡ trụ niệu.
   - *Ký sinh trùng:* Soi tươi nước muối sinh lý/Lugol hoặc làm tiêu bản tập trung (Formol-Ether) / giọt dày–giọt mỏng nhuộm Giemsa.
2. **Nhuộm & Kiểm soát chất lượng nhuộm:** Kiểm tra pH dung dịch đệm (ví dụ `pH 6.8` cho MGG/Giemsa), lọc thuốc nhuộm tránh cặn giả hình thái, chạy tiêu bản chứng dương/âm (đặc biệt với Gram và Ziehl-Neelsen).
3. **Số hóa ảnh phục vụ Atlas (`TO-BE` Content Ingestion):** Chụp đúng vùng `monolayer`, cân bằng trắng chuẩn, gắn tọa độ mũi tên chuẩn hóa (`normalized x, y ∈ [0, 1]`), kiểm duyệt hình thái bởi `2` chuyên gia (`peer-reviewed`) và chạy kiểm tra loại bỏ PII/EXIF.

---

## 4. Quy trình Đọc Tiêu bản (`Microscopy Reading Workflow`)

- **Bước 1 — Đánh giá chất lượng lam kính (Vật kính `10×`):** Xác nhận độ dày, màu nhuộm, sự phân bố đồng đều và loại trừ vùng hồng cầu chồng chất hoặc có cặn thuốc nhuộm.
- **Bước 2 — Sàng lọc diện rộng (`10×` / `40×`):** Tìm các thành phần kích thước lớn (trụ niệu, cụm tế bào, trứng KST, cụm tiểu cầu ở rìa lam).
- **Bước 3 — Định danh chi tiết (`40×` / `100×` dầu):** Di chuyển theo đường chữ chi (`battlement pattern` trên lam máu), quan sát hình thái nhân, chất nhiễm sắc, bào tương, hạt và đối chiếu chẩn đoán phân biệt (`Dễ nhầm với`).
- **Bước 4 — Ghi nhận & Đối chiếu trong Phần mềm (`TO-BE`):**
  - *Chế độ Tra cứu (`WF-005`):* Duyệt chuyên ngành / tìm kiếm đối tượng → đọc tiêu chí nhận dạng + chẩn đoán phân biệt → bật/tắt lớp chú thích mũi tên (`FEAT-043`) → phóng to `zoom/pan` & so sánh song song 2 tế bào dễ nhầm.
  - *Chế độ Luyện đọc (`WF-010` — thiết kế `TO-BE` độc lập, `AS-IS` là `ACCESS_RESTRICTED`):* Hệ thống phát đề ảnh ẩn nhãn → người học chọn đáp án (tùy chọn bật gợi ý mũi tên) → nộp bài → hiển thị đáp án đúng + vùng khoanh đối tượng + giải thích vì sao phân biệt với đáp án chọn nhầm.

---

## 5. Tiêu chí Đánh giá Hình thái học (`Morphological Evaluation Criteria`)

| Nhóm tiêu bản | Bộ tiêu chí nhận diện chuẩn hóa (`[PRACTICE]` — `ICSH` / `WHO`) | Bắt buộc có trường `Dễ nhầm với` |
| --- | --- | --- |
| **Tế bào máu (`Huyết học`)** | Kích thước tế bào (µm), tỷ lệ Nhân/Bào tương (`N:C`), hình dạng nhân (chia múi/thắt eo/tròn), cấu trúc chất nhiễm sắc (thô/mịn), hạt nhân (`nucleoli`), màu sắc & loại hạt bào tương (`azurophilic`/`specific`), thể vùi. | Ví dụ: Neutrophil đũa vs chia múi; Lymphocyte phản ứng vs Blast; Monocyte vs Metamyelocyte. |
| **Vi sinh vật (`Vi khuẩn`)** | Bắt màu Gram/AFB, hình dạng (cầu/trực/xoắn), cách sắp xếp (đơn/đôi/chuỗi/chùm), nội bào vs ngoại bào (trong bạch cầu), bào tử/vỏ. | Ví dụ: Cặn thuốc nhuộm Gram dương giả cầu khuẩn; trực khuẩn Gram dương mất màu giả Gram âm. |
| **Cặn nước tiểu** | Hình dạng/kích thước, độ chiết quang, bờ tế bào, pH nước tiểu tương thích (với tinh thể), cấu trúc nền trụ. | Ví dụ: Hồng cầu vs nấm men nảy chồi vs tinh thể canxi oxalat hình tròn; sợi nhầy vs trụ trong. |
| **Ký sinh trùng** | Kích thước (µm), lớp vỏ trứng, nắp/gai trứng, số nhân bào nang, hình dạng thể tư dưỡng/nhẫn/giao bào. | Ví dụ: Phấn hoa/sợi thực vật giả trứng giun; tiểu cầu chồng lên hồng cầu giả thể nhẫn *Plasmodium*. |

---

## 6. Trạng thái Thực hiện (`Execution & Lifecycle States` — `TO-BE`)

```mermaid
stateDiagram-v2
    [*] --> DraftSlide: Nhập ảnh nguồn mở/tự chụp + xóa EXIF/PII
    DraftSlide --> PeerReview: Gắn tọa độ mũi tên + metadata chuyên môn
    PeerReview --> PublishedAtlas: Chuyên gia phê duyệt + xác nhận giấy phép
    PeerReview --> RejectedPiiOrQuality: Lỗi chất lượng nhuộm / nghi PII / thiếu bản quyền
    PublishedAtlas --> Archived: Thay thế bằng ảnh rõ hơn
```

- **Trạng thái phiên `Luyện đọc` (`WF-010` `TO-BE`):** `Configured(Specialty, Count, Difficulty)` → `InProgress(Question_i, HintUsed?)` → `Submitted` → `Graded(Score, ConfusionMatrix, ReviewMode)`.

---

## 7. Kết quả và Báo cáo (`Outputs & Reports`)

- **Trên Atlas (`WF-005`):** Thẻ hình thái học chuẩn hóa (`Đặc điểm nhận dạng`, `Dễ nhầm với`, `Căn cứ`), lưới ảnh độ phân giải cao hỗ trợ `zoom/pan` + toggle mũi tên (`[x] Hiện mũi tên`), ghi công bản quyền `CC BY 4.0` rõ trên từng ảnh.
- **Trên Chế độ Luyện đọc (`WF-010` `TO-BE`):** Báo cáo kết quả phiên luyện tập gồm điểm tổng (`%`), thời gian trung bình/tiêu bản, **ma trận nhầm lẫn (Confusion Matrix)** chỉ ra các cặp tế bào người học hay nhầm nhất, và lịch sử tiến bộ cá nhân (riêng tư theo `user_id`, có thể xuất chứng chỉ tự học nội bộ cho hồ sơ đào tạo `MOD-004` `6.2`).

---

## 8. Các Tình huống Ngoại lệ (`Exception Handling`)

1. **Ảnh tiêu bản lỗi/mất kết nối CDN (`Image Load Failure`):** Hiển thị placeholder kèm thông báo lỗi sạch và nút thử tải lại; không để vỡ lưới 5 cột/3 cột.
2. **Tiêu bản đóng góp vi phạm chống PII hoặc thiếu giấy phép (`BR-013`):** Hệ thống tự động loại bỏ EXIF và chặn xuất bản nếu ảnh có nhãn viết tay bệnh nhân hoặc thiếu trường `license_code`/`attribution_text` (`422 MISSING_LICENSE_OR_PII_RISK`).
3. **Hình thái không điển hình / chất lượng nhuộm kém:** Cho phép gắn cờ `ATYPICAL_OR_ARTIFACT_EXAMPLE` để tách riêng thành nhóm bài học nhận diện nhiễu (không trộn vào ngân hàng câu hỏi chuẩn gây tranh cãi chấm điểm).
4. **Giới hạn `AS-IS` còn `UNKNOWN` / `ACCESS_RESTRICTED`:** Toàn bộ nội dung 3 chuyên ngành `Vi khuẩn`/`Cặn nước tiểu`/`Kí sinh trùng` (`SCR-037`–`039`), giao diện & cơ chế chấm điểm thực tế của `Luyện đọc tế bào` (`SCR-017`/`WF-010`), và cơ chế zoom/pan JS của Lightbox trên XN360 giữ nguyên **`ACCESS_RESTRICTED` / `UNKNOWN`**.

- **Nguồn tham khảo:** `ICSH` (*Recommendations for the standardization of nomenclature and grading of peripheral blood cell morphological features*, Palmer et al., *Int J Lab Hematol* 2015); `CLSI H20-A2` (*Reference Leukocyte (WBC) Differential Count*, 2nd ed., cập nhật `H20-Ed3`); `CLSI GP16-A3` (*Urinalysis*, thay bởi `PRE05`); `WHO Basic Laboratory Procedures in Clinical Bacteriology / Medical Parasitology`; bộ dữ liệu mã mở `CC BY 4.0` (Matek et al., TCIA 2021; Acevedo et al., 2020); `EV-005`, `EV-011`.
