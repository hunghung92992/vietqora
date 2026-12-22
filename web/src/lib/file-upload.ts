import { apiClient } from "@/lib/api";
import type { CommitUploadResponse } from "@/lib/types";

export const ALLOWED_LOGO_MIME_TYPES = [
  "image/png",
  "image/jpeg",
  "image/webp",
] as const;

export const MAX_LOGO_SIZE_BYTES = 2 * 1024 * 1024; // 2 MB

const MIME_TO_EXTENSIONS: Record<string, readonly string[]> = {
  "image/png": ["png"],
  "image/jpeg": ["jpg", "jpeg"],
  "image/webp": ["webp"],
};

/**
 * Tính mã băm SHA-256 (64 ký tự hex thường) của tệp ngay tại trình duyệt bằng Web Crypto API.
 */
export async function computeFileSha256Hex(file: File): Promise<string> {
  if (!window.crypto?.subtle) {
    throw new Error(
      "Trình duyệt không hỗ trợ Web Crypto API (crypto.subtle) để tính mã băm SHA-256.",
    );
  }
  const buffer = await file.arrayBuffer();
  const hashBuffer = await window.crypto.subtle.digest("SHA-256", buffer);
  const bytes = new Uint8Array(hashBuffer);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Kiểm định tệp logo cơ quan phía client trước khi gọi presign (đồng bộ 100% với tầng Rust):
 * - Chỉ chấp nhận PNG, JPEG, WebP và bắt buộc phần mở rộng khớp đúng MIME (chặn tuyệt đối SVG/HTML).
 * - Tối đa 2 MB.
 */
export function validateLabLogoFile(file: File): string | null {
  const mime = file.type.trim().toLowerCase();
  const trimmedName = file.name.trim();
  const lastDot = trimmedName.lastIndexOf(".");
  const ext = lastDot > 0 ? trimmedName.slice(lastDot + 1).toLowerCase() : "";
  const allowedExts = MIME_TO_EXTENSIONS[mime];

  if (!allowedExts || !allowedExts.includes(ext)) {
    return "Logo cơ quan chỉ hỗ trợ định dạng PNG, JPEG hoặc WebP và phần mở rộng phải khớp định dạng ảnh (không chấp nhận SVG hoặc tệp khác).";
  }

  if (file.size <= 0) {
    return "Tệp logo rỗng, vui lòng chọn ảnh hợp lệ.";
  }

  if (file.size > MAX_LOGO_SIZE_BYTES) {
    return "Dung lượng logo cơ quan vượt quá giới hạn tối đa 2 MB.";
  }

  return null;
}

/**
 * Thực thi luồng tải logo 2 bước chuẩn VIETQORA:
 * 1. Tính SHA-256 bằng crypto.subtle.digest
 * 2. POST /api/v1/files/presign (owner_module = MOD-017, slot_code = LAB_LOGO)
 * 3. PUT trực tiếp nhị phân lên Presigned PUT URL (khóa Content-Type)
 * 4. POST /api/v1/files/commit xác minh toàn vẹn SHA-256 & thăng hạng key đích bất biến
 */
export async function uploadLabLogoTwoStep(
  tenantId: string,
  file: File,
): Promise<CommitUploadResponse> {
  const validationError = validateLabLogoFile(file);
  if (validationError) {
    throw new Error(validationError);
  }

  const sha256 = await computeFileSha256Hex(file);
  const mimeType = file.type.trim().toLowerCase();

  const presign = await apiClient.presignFileUpload({
    owner_module: "MOD-017",
    owner_id: tenantId,
    slot_code: "LAB_LOGO",
    file_name: file.name,
    mime_type: mimeType,
    file_size_bytes: file.size,
    client_sha256: sha256,
  });

  let putResponse: Response;
  try {
    putResponse = await fetch(presign.upload_url, {
      method: "PUT",
      headers: {
        "Content-Type": presign.content_type,
      },
      body: file,
    });
  } catch (err) {
    throw new Error(
      err instanceof Error
        ? `Không thể tải tệp lên kho lưu trữ S3 (${err.message}).`
        : "Không thể tải tệp lên kho lưu trữ S3.",
    );
  }

  if (!putResponse.ok) {
    throw new Error(
      `Kho lưu trữ S3 từ chối tệp tải lên (HTTP ${putResponse.status}).`,
    );
  }

  return apiClient.commitFileUpload({
    file_id: presign.file_id,
    s3_key: presign.s3_key,
    sha256,
  });
}

export const ALLOWED_EVIDENCE_MIME_TYPES = [
  "application/pdf",
  "image/png",
  "image/jpeg",
  "image/webp",
  "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
] as const;

export const MAX_EVIDENCE_SIZE_BYTES = 20 * 1024 * 1024; // 20 MB

const EVIDENCE_MIME_TO_EXTENSIONS: Record<string, readonly string[]> = {
  "application/pdf": ["pdf"],
  "image/png": ["png"],
  "image/jpeg": ["jpg", "jpeg"],
  "image/webp": ["webp"],
  "application/vnd.openxmlformats-officedocument.wordprocessingml.document": ["docx"],
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet": ["xlsx"],
  "text/csv": ["csv"],
};

const MOD004_MEDIA_MIME_TO_EXTENSIONS: Record<string, readonly string[]> = {
  ...EVIDENCE_MIME_TO_EXTENSIONS,
  "video/mp4": ["mp4"],
  "video/webm": ["webm"],
  "audio/mpeg": ["mp3"],
  "audio/wav": ["wav"],
  "audio/ogg": ["ogg"],
  "audio/mp4": ["m4a"],
  "audio/webm": ["weba"],
};

function normalizeEvidenceMime(rawMime: string, ext: string): string {
  const mime = rawMime.trim().toLowerCase();
  if (mime === "audio/mp3") return "audio/mpeg";
  if (mime === "audio/x-wav" || mime === "audio/wave") return "audio/wav";
  if (mime === "audio/x-m4a") return "audio/mp4";
  if (!mime) {
    const byExt: Record<string, string> = {
      mp3: "audio/mpeg",
      wav: "audio/wav",
      ogg: "audio/ogg",
      m4a: "audio/mp4",
      weba: "audio/webm",
      mp4: "video/mp4",
      webm: "video/webm",
      csv: "text/csv",
    };
    return byExt[ext] ?? "";
  }
  return mime;
}

export function validateEvidenceFile(file: File, allowMedia = false): string | null {
  const trimmedName = file.name.trim();
  const lastDot = trimmedName.lastIndexOf(".");
  const ext = lastDot > 0 ? trimmedName.slice(lastDot + 1).toLowerCase() : "";
  const mime = normalizeEvidenceMime(file.type, ext);
  const table = allowMedia ? MOD004_MEDIA_MIME_TO_EXTENSIONS : EVIDENCE_MIME_TO_EXTENSIONS;
  const allowedExts = table[mime];

  if (!allowedExts || !allowedExts.includes(ext)) {
    return allowMedia
      ? "Chỉ chấp nhận tệp PDF, DOCX, XLSX, CSV, ảnh (PNG/JPG/WebP), âm thanh (MP3/WAV/OGG/M4A/WEBA) hoặc video (MP4/WebM)."
      : "Chỉ chấp nhận tệp PDF, PNG, JPEG, WebP, DOCX hoặc XLSX có phần mở rộng khớp định dạng.";
  }
  if (file.size <= 0) {
    return "Tệp rỗng, vui lòng chọn tệp hợp lệ.";
  }
  if (file.size > MAX_EVIDENCE_SIZE_BYTES) {
    return "Dung lượng tệp vượt quá giới hạn tối đa 20 MB.";
  }
  return null;
}

/**
 * Tải tệp bằng chứng (chứng chỉ hiệu chuẩn, biên bản bảo trì, COA lô hóa chất, hồ sơ 2429-BYT...) theo luồng 2 bước SHA-256.
 */
export async function uploadEvidenceFileTwoStep(params: {
  ownerModule: string;
  ownerId: string;
  slotCode?: string;
  file: File;
}): Promise<CommitUploadResponse> {
  const allowMedia = params.ownerModule.toUpperCase() === "MOD-004";
  const validationError = validateEvidenceFile(params.file, allowMedia);
  if (validationError) {
    throw new Error(validationError);
  }

  const sha256 = await computeFileSha256Hex(params.file);
  const lastDot = params.file.name.trim().lastIndexOf(".");
  const ext = lastDot > 0 ? params.file.name.trim().slice(lastDot + 1).toLowerCase() : "";
  const mimeType = normalizeEvidenceMime(params.file.type, ext);

  const presign = await apiClient.presignFileUpload({
    owner_module: params.ownerModule,
    owner_id: params.ownerId,
    slot_code: params.slotCode,
    file_name: params.file.name,
    mime_type: mimeType,
    file_size_bytes: params.file.size,
    client_sha256: sha256,
  });

  let putResponse: Response;
  try {
    putResponse = await fetch(presign.upload_url, {
      method: "PUT",
      headers: {
        "Content-Type": presign.content_type,
      },
      body: params.file,
    });
  } catch (err) {
    throw new Error(
      err instanceof Error
        ? `Không thể tải tệp lên kho lưu trữ S3 (${err.message}).`
        : "Không thể tải tệp lên kho lưu trữ S3.",
    );
  }

  if (!putResponse.ok) {
    throw new Error(
      `Kho lưu trữ S3 từ chối tệp tải lên (HTTP ${putResponse.status}).`,
    );
  }

  return apiClient.commitFileUpload({
    file_id: presign.file_id,
    s3_key: presign.s3_key,
    sha256,
  });
}
