import { ApiError, apiRequest, buildApiUrl, getInMemoryAccessToken, getSuperSessionId } from "@/lib/api";
import type { ClustersReport, ManagementReviewRequest, MultiLabReport, QisReport, SavedReport } from "./types";

async function downloadRaw(format: "csv" | "json"): Promise<void> {
  const headers = new Headers({ Accept: format === "csv" ? "text/csv, application/problem+json" : "application/json, application/problem+json" });
  const token = getInMemoryAccessToken();
  const superSession = getSuperSessionId();
  if (token) headers.set("Authorization", `Bearer ${token}`);
  if (superSession) headers.set("X-Super-Session-Id", superSession);
  const response = await fetch(buildApiUrl(`/reports/raw?format=${format}`), { credentials: "include", headers });
  const contentType = response.headers.get("content-type") ?? "";
  if (!response.ok) {
    const payload: unknown = contentType.includes("json") ? await response.json().catch(() => null) : await response.text();
    const problem = payload && typeof payload === "object" && "detail" in payload ? payload as { detail?: string; code?: string; title?: string; status?: number; trace_id?: string; errors?: unknown } : null;
    throw new ApiError({ status: problem?.status ?? response.status, detail: problem?.detail ?? (typeof payload === "string" ? payload : "Xuất dữ liệu thô thất bại."), code: problem?.code ?? "INTERNAL", title: problem?.title, trace_id: problem?.trace_id, errors: problem?.errors });
  }
  const blob = await response.blob();
  if (!blob.size) throw new ApiError({ status: 500, code: "INTERNAL", title: "EMPTY_EXPORT", detail: "Dữ liệu thô trả về bị rỗng." });
  saveBlob(blob, `reports.${format}`);
}

async function exportManagementReview(body: ManagementReviewRequest): Promise<{ blob: Blob; sha256: string | null; filename: string }> {
  const headers = new Headers({ Accept: "application/vnd.openxmlformats-officedocument.wordprocessingml.document, application/vnd.openxmlformats-officedocument.spreadsheetml.sheet, application/zip, application/problem+json", "Content-Type": "application/json" });
  const token = getInMemoryAccessToken();
  const superSession = getSuperSessionId();
  if (token) headers.set("Authorization", `Bearer ${token}`);
  if (superSession) headers.set("X-Super-Session-Id", superSession);
  const response = await fetch(buildApiUrl("/reports/management-review/export"), { method: "POST", credentials: "include", headers, body: JSON.stringify(body) });
  const contentType = response.headers.get("content-type") ?? "";
  if (!response.ok) {
    const payload: unknown = contentType.includes("json") ? await response.json().catch(() => null) : await response.text();
    const problem = payload && typeof payload === "object" && "detail" in payload ? payload as { detail?: string; code?: string; title?: string; status?: number; trace_id?: string; errors?: unknown } : null;
    throw new ApiError({ status: problem?.status ?? response.status, detail: problem?.detail ?? (typeof payload === "string" ? payload : "Xuất gói xem xét thất bại."), code: problem?.code ?? "INTERNAL", title: problem?.title, trace_id: problem?.trace_id, errors: problem?.errors });
  }
  const blob = await response.blob();
  if (!blob.size) throw new ApiError({ status: 500, code: "INTERNAL", title: "EMPTY_EXPORT", detail: "Tệp xuất trả về bị rỗng." });
  const disposition = response.headers.get("content-disposition") ?? "";
  const match = /filename="?([^\";]+)"?/i.exec(disposition);
  return { blob, sha256: response.headers.get("X-Report-Sha256"), filename: match?.[1] ?? `management-review.${body.format}` };
}

function saveBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  try { anchor.href = url; anchor.download = filename; anchor.rel = "noopener"; document.body.appendChild(anchor); anchor.click(); } finally { anchor.remove(); URL.revokeObjectURL(url); }
}

export const reportsApi = {
  qis: (from: string, to: string) => apiRequest<QisReport>(`/reports/qis?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`),
  clusters: (from: string, to: string) => apiRequest<ClustersReport>(`/reports/clusters?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`),
  multiLab: () => apiRequest<MultiLabReport>("/reports/multi-lab"),
  saved: () => apiRequest<SavedReport[]>("/reports/saved"),
  raw: downloadRaw,
  managementReview: async (body: ManagementReviewRequest) => {
    const result = await exportManagementReview(body);
    saveBlob(result.blob, result.filename);
    return result.sha256;
  },
};
