import {
  ApiError,
  apiRequest,
  buildApiUrl,
  getInMemoryAccessToken,
  getSuperSessionId,
} from "@/lib/api";
import type {
  HivCabinetDto,
  HivCabinetView,
  HivEvalStatus,
  HivEvidenceDto,
  HivInheritResult,
  HivLogType,
  HivSpecimenLogDto,
  HivStorageBoxDto,
  HivStorageSlot,
  HivStrategyPanelDto,
  HivVerifyResult,
} from "./types";

function buildAuthHeaders(extra?: Record<string, string>): Headers {
  const headers = new Headers(extra);
  const token = getInMemoryAccessToken();
  const superSession = getSuperSessionId();
  if (token) headers.set("Authorization", `Bearer ${token}`);
  if (superSession) headers.set("X-Super-Session-Id", superSession);
  return headers;
}

async function parseErrorResponse(response: Response, fallback: string): Promise<ApiError> {
  const ct = response.headers.get("content-type") ?? "";
  const payload: unknown = ct.includes("json")
    ? await response.json().catch(() => null)
    : await response.text().catch(() => "");
  const problem =
    payload && typeof payload === "object" && "detail" in payload
      ? (payload as { detail?: string; code?: string; title?: string; status?: number; trace_id?: string })
      : null;
  return new ApiError({
    status: problem?.status ?? response.status,
    detail: problem?.detail ?? (typeof payload === "string" && payload ? payload : fallback),
    code: problem?.code ?? "INTERNAL",
    title: problem?.title,
    trace_id: problem?.trace_id,
  });
}

function saveBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  try {
    anchor.href = url;
    anchor.download = filename;
    anchor.rel = "noopener";
    document.body.appendChild(anchor);
    anchor.click();
  } finally {
    anchor.remove();
    URL.revokeObjectURL(url);
  }
}

async function downloadBinary(path: string, accept: string, fallbackName: string): Promise<void> {
  const response = await fetch(buildApiUrl(path), {
    credentials: "include",
    headers: buildAuthHeaders({ Accept: `${accept}, application/problem+json` }),
  });
  if (!response.ok) {
    throw await parseErrorResponse(response, "Tải tệp Tủ hồ sơ HIV thất bại.");
  }
  const blob = await response.blob();
  if (!blob.size) {
    throw new ApiError({ status: 500, code: "INTERNAL", detail: "Tệp xuất trả về bị rỗng." });
  }
  const disp = response.headers.get("content-disposition") ?? "";
  const match = /filename="?([^";]+)"?/i.exec(disp);
  saveBlob(blob, match?.[1] ?? fallbackName);
}

export const hivDossierApi = {
  getCabinet: (year: number) => apiRequest<HivCabinetView>(`/hiv-dossier/cabinets/${year}`),

  patchEvaluation: (year: number, itemCode: string, payload: { status: HivEvalStatus | null; comment: string }) =>
    apiRequest<HivCabinetDto>(`/hiv-dossier/cabinets/${year}/evaluations/${encodeURIComponent(itemCode)}`, {
      method: "PATCH",
      body: payload,
    }),

  inheritMultiYear: (year: number) =>
    apiRequest<HivInheritResult>(`/hiv-dossier/cabinets/${year}/inherit-multi-year`, { method: "POST" }),

  lockCabinet: (year: number) =>
    apiRequest<HivCabinetDto>(`/hiv-dossier/cabinets/${year}/lock`, { method: "POST" }),

  reopenCabinet: (year: number, reason: string) =>
    apiRequest<HivCabinetDto>(`/hiv-dossier/cabinets/${year}/reopen`, { method: "POST", body: { reason } }),

  verifyCabinet: (year: number) =>
    apiRequest<HivVerifyResult>(`/hiv-dossier/cabinets/${year}/verify`),

  listEvidence: (params?: { drawer_no?: number; item_code?: string; scope?: string; status?: string }) => {
    const q = new URLSearchParams();
    if (params?.drawer_no) q.set("drawer_no", String(params.drawer_no));
    if (params?.item_code) q.set("item_code", params.item_code);
    if (params?.scope) q.set("scope", params.scope);
    if (params?.status) q.set("status", params.status);
    const qs = q.toString();
    return apiRequest<HivEvidenceDto[]>(`/hiv-dossier/evidence${qs ? `?${qs}` : ""}`);
  },

  createEvidence: (payload: Record<string, unknown>) =>
    apiRequest<HivEvidenceDto>("/hiv-dossier/evidence", { method: "POST", body: payload }),

  patchEvidence: (id: string, payload: Record<string, unknown>) =>
    apiRequest<HivEvidenceDto>(`/hiv-dossier/evidence/${id}`, { method: "PATCH", body: payload }),

  listStrategyPanels: () => apiRequest<HivStrategyPanelDto[]>("/hiv-dossier/strategy-panels"),

  createStrategyPanel: (payload: Record<string, unknown>) =>
    apiRequest<HivStrategyPanelDto>("/hiv-dossier/strategy-panels", { method: "POST", body: payload }),

  patchStrategyPanel: (id: string, payload: Record<string, unknown>) =>
    apiRequest<HivStrategyPanelDto>(`/hiv-dossier/strategy-panels/${id}`, { method: "PATCH", body: payload }),

  listStorageBoxes: () => apiRequest<HivStorageBoxDto[]>("/hiv-dossier/storage-boxes"),

  createStorageBox: (payload: Record<string, unknown>) =>
    apiRequest<HivStorageBoxDto>("/hiv-dossier/storage-boxes", { method: "POST", body: payload }),

  patchStorageBox: (id: string, payload: { status?: string; slots_json?: HivStorageSlot[] }) =>
    apiRequest<HivStorageBoxDto>(`/hiv-dossier/storage-boxes/${id}`, { method: "PATCH", body: payload }),

  listSpecimenLogs: (logType?: HivLogType) =>
    apiRequest<HivSpecimenLogDto[]>(`/hiv-dossier/specimen-logs${logType ? `?log_type=${logType}` : ""}`),

  createSpecimenLog: (payload: Record<string, unknown>) =>
    apiRequest<HivSpecimenLogDto>("/hiv-dossier/specimen-logs", { method: "POST", body: payload }),

  exportXlsx: (year: number) =>
    downloadBinary(
      `/hiv-dossier/cabinets/${year}/export/xlsx`,
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      `vietqora_hiv_dossier_${year}.xlsx`,
    ),

  exportZip: (year: number) =>
    downloadBinary(
      `/hiv-dossier/cabinets/${year}/export/zip`,
      "application/zip",
      `vietqora_hiv_dossier_${year}.zip`,
    ),

  exportTemplateDocx: (code: string) =>
    downloadBinary(
      `/hiv-dossier/templates/${encodeURIComponent(code)}/docx`,
      "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      `${code.toLowerCase()}.docx`,
    ),
};
