import { apiClient } from "@/lib/api";
import type { CommitUploadResponse } from "@/lib/types";

export const MAX_GUIDE_VIDEO_SIZE_BYTES = 50 * 1024 * 1024;

export function validateGuideVideoFile(file: File): string | null {
  const extension = file.name.split(".").pop()?.toLowerCase();
  if (extension !== "mp4" && extension !== "webm") {
    return "Video hướng dẫn chỉ chấp nhận tệp .mp4 hoặc .webm.";
  }
  if (file.size <= 0) return "Tệp video rỗng. Vui lòng chọn tệp hợp lệ.";
  if (file.size > MAX_GUIDE_VIDEO_SIZE_BYTES) {
    return "Dung lượng video vượt quá giới hạn 50 MB.";
  }
  return null;
}

export async function uploadValidationGuideVideo(
  guideId: string,
  file: File,
): Promise<CommitUploadResponse> {
  const validationError = validateGuideVideoFile(file);
  if (validationError) throw new Error(validationError);
  if (!window.crypto?.subtle) {
    throw new Error("Trình duyệt không hỗ trợ Web Crypto API để tính SHA-256.");
  }

  const extension = file.name.split(".").pop()?.toLowerCase();
  const mimeType = extension === "webm" ? "video/webm" : "video/mp4";
  const hashBuffer = await window.crypto.subtle.digest("SHA-256", await file.arrayBuffer());
  const sha256 = Array.from(new Uint8Array(hashBuffer), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
  const presign = await apiClient.presignFileUpload({
    owner_module: "MOD-002",
    owner_id: guideId,
    slot_code: "VALIDATION_GUIDE_VIDEO",
    file_name: file.name,
    mime_type: mimeType,
    file_size_bytes: file.size,
    client_sha256: sha256,
  });

  const response = await fetch(presign.upload_url, {
    method: "PUT",
    headers: { "Content-Type": presign.content_type },
    body: file,
  });
  if (!response.ok) {
    throw new Error("Kho lưu trữ từ chối tải video (HTTP " + response.status + ").");
  }
  return apiClient.commitFileUpload({
    file_id: presign.file_id,
    s3_key: presign.s3_key,
    sha256,
  });
}
