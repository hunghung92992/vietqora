import QRCode from "qrcode";

export function isValidOtpauthUri(uri: string): boolean {
  const trimmed = uri.trim();
  return (
    trimmed.startsWith("otpauth://totp/") &&
    trimmed.includes("secret=") &&
    trimmed.length <= 1024
  );
}

/**
 * Tạo ảnh QR (PNG Data URL) hoàn toàn cục bộ trên trình duyệt — tuyệt đối không gửi
 * chuỗi bí mật `otpauth://` ra bất kỳ máy chủ bên thứ ba nào.
 */
export async function generateTotpQrDataUrl(otpauthUri: string): Promise<string> {
  if (!isValidOtpauthUri(otpauthUri)) {
    throw new Error("Đường dẫn otpauth:// không hợp lệ.");
  }
  return QRCode.toDataURL(otpauthUri.trim(), {
    width: 192,
    margin: 2,
    errorCorrectionLevel: "M",
    color: {
      dark: "#0f172a",
      light: "#ffffff",
    },
  });
}
