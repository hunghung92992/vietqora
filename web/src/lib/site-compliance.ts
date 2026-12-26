export interface SiteSettings {
  compliance_footer_visible: boolean;
}

export const DEFAULT_SITE_SETTINGS: SiteSettings = {
  compliance_footer_visible: false,
};

export function resolveComplianceFooterVisible(
  settings?: Partial<SiteSettings> | null,
): boolean {
  return settings?.compliance_footer_visible === true;
}

export interface ComplianceCertificateSlot {
  id: string;
  title: string;
  subtitle: string;
  /** Đường dẫn ảnh dấu chứng nhận đặt trong `web/public/certs/...` khi đã được cấp. */
  imageUrl?: string;
  /** Đường dẫn tra cứu công khai (VD: `http://online.gov.vn/Home/WebDetails/...` hoặc `https://...`). */
  verifyUrl?: string;
  /** Mã số đăng ký / chứng nhận (tùy chọn). */
  registrationCode?: string;
}

/**
 * Danh sách ô chứng chỉ & khai báo pháp lý hiển thị ở chân trang VIETQORA.
 * Khi có chứng nhận chính thức (Bộ Công Thương, ATTT, ISO...), chỉ cần điền `imageUrl`,
 * `verifyUrl` và `registrationCode` tại đây — giao diện sẽ tự chuyển từ ô chờ sang huy hiệu xác thực.
 */
export const SITE_COMPLIANCE_CERTIFICATES: ComplianceCertificateSlot[] = [
  {
    id: "moit",
    title: "Bộ Công Thương",
    subtitle: "Khai báo / Thông báo Website (chờ cập nhật)",
  },
  {
    id: "iso-security",
    title: "Chứng chỉ An toàn Thông tin",
    subtitle: "Tiêu chuẩn bảo mật & hệ thống (chờ cập nhật)",
  },
  {
    id: "other-cert",
    title: "Chứng nhận chuyên môn khác",
    subtitle: "Vị trí dự phòng cho chứng chỉ bổ sung",
  },
];

export const SITE_OPERATOR_META = {
  brand: "VIETQORA",
  tagline: "Nền tảng Quản lý Chất lượng Phòng Xét nghiệm",
  domain: "vietqora.io.vn",
} as const;

export function isSafeCertificateUrl(raw: string | undefined): boolean {
  if (!raw) return false;
  try {
    const parsed = new URL(raw.trim());
    if (parsed.username || parsed.password) return false;
    if (parsed.protocol === "https:") return true;
    // Cổng tra cứu Bộ Công Thương Việt Nam đôi khi dùng http://online.gov.vn
    if (parsed.protocol === "http:" && parsed.hostname === "online.gov.vn") {
      return true;
    }
    return false;
  } catch {
    return false;
  }
}
