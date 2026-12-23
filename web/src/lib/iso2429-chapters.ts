export interface ChapterMeta {
  no: number;
  code: string;
  roman: string;
  title: string;
  shortTitle: string;
  hint: string;
}

export const ISO2429_CHAPTERS: readonly ChapterMeta[] = [
  { no: 1, code: "CH01", roman: "I", title: "Tổ chức và Quản lý Phòng Xét nghiệm", shortTitle: "Tổ chức & Quản lý", hint: "Sơ đồ tổ chức và mục tiêu chất lượng hằng năm." },
  { no: 2, code: "CH02", roman: "II", title: "Quản lý Tài liệu và Hồ sơ", shortTitle: "Tài liệu & Hồ sơ", hint: "Danh mục SOP đang hiệu lực, rà soát năm và lưu giữ hồ sơ." },
  { no: 3, code: "CH03", roman: "III", title: "Quản lý Nhân sự", shortTitle: "Nhân sự", hint: "Ma trận nhân sự 12 mục hồ sơ." },
  { no: 4, code: "CH04", roman: "IV", title: "Cung cấp Dịch vụ và Quản lý Khách hàng", shortTitle: "Dịch vụ & Khách hàng", hint: "Khảo sát hài lòng." },
  { no: 5, code: "CH05", roman: "V", title: "Quản lý Trang thiết bị", shortTitle: "Trang thiết bị", hint: "Hồ sơ gốc thiết bị, lịch hiệu chuẩn và bảo trì." },
  { no: 6, code: "CH06", roman: "VI", title: "Đánh giá Nội bộ", shortTitle: "Đánh giá Nội bộ", hint: "Đợt tự đánh giá 169 tiêu chí." },
  { no: 7, code: "CH07", roman: "VII", title: "Mua sắm, Vật tư, Hóa chất & Sinh phẩm", shortTitle: "Mua sắm & Hóa chất", hint: "Giấy phép lưu hành, CO/CQ hóa chất." },
  { no: 8, code: "CH08", roman: "VIII", title: "Quản lý Quá trình Xét nghiệm", shortTitle: "Quá trình XN", hint: "Nội kiểm IQC, Ngoại kiểm EQA, XNGTSD, từ chối mẫu & giá trị nguy kịch." },
  { no: 9, code: "CH09", roman: "IX", title: "Quản lý Thông tin", shortTitle: "Quản lý Thông tin", hint: "Kiểm tra truyền dữ liệu máy XN ↔ LIS ↔ HIS và bảo mật thông tin." },
  { no: 10, code: "CH10", roman: "X", title: "Sự không phù hợp, Khắc phục & Phòng ngừa", shortTitle: "SKPH & Rủi ro", hint: "" },
  { no: 11, code: "CH11", roman: "XI", title: "Cải tiến Liên tục", shortTitle: "Cải tiến Liên tục", hint: "" },
  { no: 12, code: "CH12", roman: "XII", title: "Cơ sở Vật chất và An toàn", shortTitle: "CSVC & An toàn", hint: "Sổ nhiệt độ – độ ẩm hằng ngày, thiết bị an toàn." },
];
