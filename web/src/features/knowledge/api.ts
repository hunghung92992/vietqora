import { apiRequest } from "@/lib/api";
import type {
  EvidenceFile, KnowledgeDetail, KnowledgeItem, KnowledgeScope, KnowledgeStatus,
  KnowledgeSummary, LabSummary, ModuleCode, PracticeRecord,
} from "./types";

const query = (values: Record<string, string | number | boolean | undefined>) => {
  const params = new URLSearchParams();
  Object.entries(values).forEach(([key, value]) => {
    if (value !== undefined) params.set(key, String(value));
  });
  return params.toString();
};

export const knowledgeApi = {
  list: (module: ModuleCode, scope: KnowledgeScope, status: KnowledgeStatus, q: string) =>
    apiRequest<KnowledgeItem[]>(`/knowledge/items?${query({
      module_code: module, scope, status, q: q || undefined, limit: 100,
    })}`),
  detail: (id: string) =>
    apiRequest<KnowledgeDetail>(`/knowledge/items/${encodeURIComponent(id)}`),
  summary: () => apiRequest<KnowledgeSummary>("/knowledge/summary"),
  myPractice: () => apiRequest<PracticeRecord[]>("/knowledge/practice/me"),
  labSummary: () => apiRequest<LabSummary[]>("/knowledge/practice/lab-summary"),
  create: (body: {
    module_code: ModuleCode;
    scope: "GLOBAL" | "LAB";
    title: string;
    slug: string;
    content_json: Record<string, unknown>;
    is_pinned: boolean;
    require_ack: boolean;
  }) => apiRequest<{ id: string }>("/knowledge/items", { method: "POST", body }),
  update: (id: string, body: {
    title: string;
    slug: string;
    content_json: Record<string, unknown>;
    is_pinned: boolean;
    require_ack: boolean;
  }) => apiRequest<{ id: string }>(`/knowledge/items/${encodeURIComponent(id)}`, { method: "PATCH", body }),
  publish: (id: string) =>
    apiRequest<{ id: string; status: string }>(`/knowledge/items/${encodeURIComponent(id)}/publish`, {
      method: "POST",
    }),
  archive: (id: string) =>
    apiRequest<{ id: string; status: string }>(`/knowledge/items/${encodeURIComponent(id)}/archive`, {
      method: "POST",
    }),
  practice: (id: string, answers_json: { answers: string[] }) =>
    apiRequest<PracticeRecord & { module_code: ModuleCode; item_id: string }>(
      `/knowledge/items/${encodeURIComponent(id)}/practice`,
      { method: "POST", body: { answers_json } },
    ),
  async presign(file: File, ownerId: string, module: ModuleCode): Promise<EvidenceFile> {
    const digest = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
    const client_sha256 = Array.from(new Uint8Array(digest), byte =>
      byte.toString(16).padStart(2, "0")).join("");
    const mimeType = file.type || (file.name.toLowerCase().endsWith(".glb")
      ? "model/gltf-binary"
      : "application/octet-stream");
    const signed = await apiRequest<{
      upload_url: string;
      file_id: string;
      s3_key: string;
      content_type: string;
    }>("/files/presign", {
      method: "POST",
      body: {
        owner_module: module,
        owner_id: ownerId,
        file_name: file.name,
        mime_type: mimeType,
        file_size_bytes: file.size,
        client_sha256,
      },
    });
    const upload = await fetch(signed.upload_url, {
      method: "PUT",
      headers: { "Content-Type": signed.content_type },
      body: file,
    });
    if (!upload.ok) throw new Error("Không thể tải tệp lên kho lưu trữ.");
    return apiRequest<EvidenceFile>("/files/commit", {
      method: "POST",
      body: { file_id: signed.file_id, s3_key: signed.s3_key, sha256: client_sha256 },
    });
  },
  async fileUrl(id: string) {
    const result = await apiRequest<{ download_url: string }>(
      `/files/${encodeURIComponent(id)}/download-url`,
    );
    return result.download_url;
  },
};
