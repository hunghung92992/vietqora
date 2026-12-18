# Đặc tả `/documents` và Excel 16 sheet 2429-BYT

## 1. Document Control và vòng đời

`DRAFT → PENDING → ACTIVE → OBSOLETE`. Ban hành bản mới phải transactionally: kiểm tra approver khác author, khóa version cũ thành `OBSOLETE`, ghi `superseded_by_id`, tạo audit hash, giữ SHA-256 và phát sinh lịch rà soát 12 tháng trước 30 ngày. Cấp 2/VIEWER chỉ SELECT `ACTIVE`; mọi tải tệp dùng controlled-copy watermark, mã tài liệu, version, thời điểm tải và SHA-256.

`document_acknowledgements` cho phép mỗi user đúng tenant ghi nhận đọc một bản ACTIVE duy nhất; không dùng ack để cấp quyền sửa. Mọi hồ sơ `/documents` gắn `SOP_SYNC` khi liên kết `iso2429_criteria`; lịch review đẩy sang MOD-015.

## 2. Evidence lifecycle

- `MULTI_YEAR`: một S3 object, hiệu lực theo năm, kế thừa vào cabinet OPEN; không clone object hoặc status đánh giá.
- `ANNUAL`: record riêng theo fiscal_year, sinh `MISSING` khi mở tủ.
- Khi LOCKED, cabinet lưu `pinned_evidence_snapshot_json` gồm `id`, `file_name`, `sha256`, `evidence_scope`, `valid_at_lock`, source/version. Bản SOP mới ở Y+1 không thể thay đổi snapshot Y.

## 3. Excel 16 sheet — Tọa độ cột & công thức chuẩn (từ workbook gốc)

### 3.1. Sheet `HOME`
| Ô | Nội dung |
|---|---|
| `A1` | Tên phòng XN (từ `tenants.name`) |
| `B1` | Năm tài chính (`fiscal_year`) |
| `C1` | Ngày xuất báo cáo (`now()`) |

### 3.2. Sheet `Hướng dẫn`
| Vùng | Nội dung |
|---|---|
| `A1:E1` | Tiêu đề "HƯỚNG DẪN SỬ DỤNG CÔNG CỤ CHẤM ĐIỂM 2429-BYT" |
| `A3:E10` | Giải thích 4 trạng thái: `Đ` (Đạt 100%), `MP` (Đạt một phần 50%), `K` (Không đạt 0%), `KAD` (Không áp dụng) |
| `A12:E20` | Bảng ngưỡng 6 mức chất lượng: Chưa xếp mức, Mức 1–5 (theo % điểm + điều kiện sao 1*/3*) |
| `A22:E30` | Quy tắc `MP`: chỉ khi có tiểu mục ≥ 50% đạt; `KAD`: giảm mẫu số & số sao áp dụng |

### 3.3. Sheet `Thông tin PXN`
| Hàng | Cột A (Nhãn) | Cột B (Giá trị mapping) |
|---|---|---|
| 3 | Tên cơ sở y tế | `tenants.name` |
| 4 | Tên phòng XN | `iso2429_cabinets.lab_info_json->>'lab_name'` |
| 5 | Địa chỉ | `tenants.settings_json->>'address'` |
| 6 | Mã PXN | `tenants.code` |
| 7 | Năm tài chính | `fiscal_year` |
| 8 | Người lập báo cáo | `users.full_name` (role LAB_ADMIN/TRUONG_KHOA) |
| 9 | Ngày lập | `now()::date` |
| 10 | Người duyệt | `iso2429_cabinets.locked_by` → `users.full_name` |
| 11 | Ngày duyệt | `iso2429_cabinets.locked_at::date` |

> **Zero-PII:** Từ chối mọi giá trị chứa `@`, số điện thoại, CCCD, PID/P. Chỉ cho phép metadata tổ chức.

### 3.4. Sheet `Tổng kết` (A1:K19)
| Vùng | Công thức / Mapping |
|---|---|
| `A3:J3` | Header: `Chương`, `Nội dung`, `Điểm tối đa`, `Điểm áp dụng`, `Điểm đạt`, `Tỷ lệ (%)`, `SL 1* áp dụng`, `SL 3* áp dụng`, `Đạt 1*`, `Đạt 3*` |
| `A4:A15` | `CH01`…`CH12` (tên chương) |
| `B4:B15` | Tên chương đầy đủ (từ workbook) |
| `C4:C15` | Điểm tối đa: `[23,10,21,13,30,13,23,57,11,14,21,32]` (SUM=268) |
| `D4:D15` | `=IF(COUNTIF(CHx!C7:C...,"KAD")>0, C - SUMIF(CHx!C7:C...,"KAD",CHx!B7:B...), C)` — điểm áp dụng trừ KAD |
| `E4:E15` | `=SUMPRODUCT((CHx!C7:C...="Đ")*CHx!D7:D...) + SUMPRODUCT((CHx!C7:C...="MP")*CHx!D7:D.../2)` |
| `F4:F15` | `=IF(D=0,0,E/D*100)` |
| `G4:G15` | SL 1* áp dụng: `[1,0,1,1,2,0,1,6,0,0,1,2]` (SUM=15) |
| `H4:H15` | SL 3* áp dụng: `[0,1,1,1,1,1,1,5,1,2,1,3]` (SUM=18) |
| `I4:I15` | `=COUNTIFS(CHx!C7:C...,"Đ",CHx!G7:G...,1)` — đạt sao 1* |
| `J4:J15` | `=COUNTIFS(CHx!C7:C...,"Đ",CHx!G7:G...,3)` — đạt sao 3* |
| `A16` | "Tổng số" |
| `C16` | `=SUM(C4:C15)` (= 268) |
| `D16` | `=SUM(D4:D15)` |
| `E16` | `=SUM(E4:E15)` |
| `F16` | `=IF(D16=0,0,E16/D16*100)` |
| `E18` | Mức chất lượng theo % (IFS: <20→Chưa xếp mức; 20–<35+1*→Mức1; 35–<65+1*→Mức2; 65–<85+1*+3*→Mức3; 85–<95+1*+3*→Mức4; ≥95+1*+3*→Mức5) |
| `E19` | Mức tổng hợp: thiếu bất kỳ `1*` áp dụng → **Chưa xếp mức**; đủ `1*` nhưng thiếu `3*` ở Mức 3–5 → hạ **Mức 2** |

### 3.5. 12 Sheet `Chương 1`…`Chương 12` (mỗi sheet)
| Vùng | Nội dung |
|---|---|
| `A1:K1` | "KẾT QUẢ ĐÁNH GIÁ 2429" |
| `A3` | Tên Chương (vd: "Chương 1: Tổ chức và Quản trị PXN") |
| `A5` | "Người đánh giá" → `users.full_name` |
| `D5` | "Ngày đánh giá" → `now()::date` |
| `A7:G7` | Header: `NỘI DUNG`, `Điểm tối đa`, `Đánh giá (Đ/MP/K/KAD)`, `Điểm áp dụng`, `Điểm đạt`, `Nhận xét`, `Nội dung minh chứng (tham khảo)` |
| `A8:G...` | Danh sách tiêu chí chương (từ manifest 169 criteria) |
| Cột B | `max_score` (từ workbook) |
| Cột C | Validation list: `Đ`,`MP`,`K`,`KAD` (Data → Validation) |
| Cột D | `=IF(C="KAD",0,B)` |
| Cột E | `=IF(C="Đ",D,IF(C="MP",D/2,0))` |
| Cột F | Nhận xét tự do (text) |
| Cột G | Minh chứng tham khảo (text, từ `live_links_json` + SOP + S3) |

### 3.6. Import/Export Rules
- **Whitelist mã tiêu chí:** Chỉ chấp nhận mã có trong manifest 169 (so khớp `criterion_code` + `chapter_no`).
- **Validation trạng thái:** Theo sheet `Hướng dẫn` (Đ/MP/K/KAD).
- **Chống Formula Injection:** Ô text (Nhận xét, Minh chứng) nếu bắt đầu bằng `=`, `+`, `-`, `@` → escape `'=` hoặc từ chối import (log error).
- **Không thực thi công thức người dùng:** Export sinh công thức canonical ở `Tổng kết` (D/E/F/G/H/I/J) nhưng KHÔNG chạy công thức nhập từ file.
- **Round-trip canonical JSON:** So sánh 169 tiêu chí × {`criterion_code`, `max_score`, `star_level`, `status`, `sub_items_json`, `applied_max`, `earned`, `live_links_json`}.

## 4. Xuất báo cáo

`vietqora-reports` tạo:
- **Excel 16 sheet** (`.xlsx`): `rust_xlsxwriter`, nhúng công thức canonical, font tiếng Việt có dấu.
- **PDF Tổng kết** (`.pdf`): `typst`, vector, chân trang mã SOP động (`sop_documents.doc_code`/`version`).
- **ZIP 12 thư mục:** Mỗi chương 1 thư mục chứa S3 snapshot + SOP ACTIVE + live-link JSON.
- **`manifest_sha256.txt`**: SHA-256 từng file + workbook + snapshot cabinet.
- **Inspector View:** Ẩn đơn giá/thành tiền (cờ `hide_financial_inspector_view`), chỉ dữ liệu được phép.

## 5. Test bắt buộc (TV-2429-01..10)

| Vector | Mục tiêu | Đầu vào | Kỳ vọng |
|---|---|---|---|
| TV-2429-01 | Baseline workbook | File gốc | 16 sheet, 169 criteria, 226 subitems, 268 điểm, 15 sao 1*, 18 sao 3* |
| TV-2429-02 | All Đ | Tất cả `Đ` | `applied=268`, `earned=268`, `%=100`, Mức 5 |
| TV-2429-03 | All K | Tất cả `K` | `earned=0`, `%=0`, Chưa xếp mức |
| TV-2429-04 | MP ngưỡng 50% | 50% tiểu mục đạt | `earned=applied/2` đúng điều kiện; lưu tiểu mục |
| TV-2429-05 | KAD mẫu số & sao | Chọn `KAD` | `applied_max=0`, trừ mẫu số 268, sao không yêu cầu |
| TV-2429-06 | Thiếu `1*` | 95% điểm, thiếu 1 tiêu chí `1*` áp dụng | Tổng hợp = **Chưa xếp mức** |
| TV-2429-07 | Thiếu `3*` | 95% điểm + đủ 100% `1*`, thiếu `3*` | Tổng hợp = **Mức 2** |
| TV-2429-08 | MULTI_YEAR inherit | Tạo tủ Y+1 inherit | Cùng `sha256`, không copy S3; ANNUAL = `MISSING` |
| TV-2429-09 | Snapshot LOCKED | Chốt Y → sửa Y+1 | Snapshot Y bất biến; `verify-chain=VALID` |
| TV-2429-10 | Round-trip + Formula Injection | Export→Import | Canonical JSON khớp 100%; `=`,`+`,`-`,`@` bị escape/từ chối |
