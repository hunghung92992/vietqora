import {
  ApiError,
  apiRequest,
  buildApiUrl,
  getInMemoryAccessToken,
  getSuperSessionId,
} from "@/lib/api";
import type {
  CabinetResponse,
  CriterionStatusCode,
  EnvLogItem,
  EvidenceDto,
  EvidencePatchPayload,
  ImportXlsxResult,
  InheritResult,
  LiveLinksResponse,
  PersonnelMatrixResponse,
  ReferralLabItem,
  RegulatoryDocItem,
  RiskItem,
  SafetyCheckItem,
  SubItemEval,
  SurveyItem,
  VerifySnapshotResult,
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
    throw await parseErrorResponse(response, "Tải tệp hồ sơ 2429-BYT thất bại.");
  }
  const blob = await response.blob();
  if (!blob.size) {
    throw new ApiError({ status: 500, code: "INTERNAL", detail: "Tệp xuất trả về bị rỗng." });
  }
  const disp = response.headers.get("content-disposition") ?? "";
  const match = /filename="?([^";]+)"?/i.exec(disp);
  saveBlob(blob, match?.[1] ?? fallbackName);
}

async function uploadImportXlsx(year: number, file: File): Promise<ImportXlsxResult> {
  const buffer = await file.arrayBuffer();
  const response = await fetch(buildApiUrl(`/iso2429/cabinets/${year}/import/xlsx`), {
    method: "POST",
    credentials: "include",
    headers: buildAuthHeaders({
      "Content-Type": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      Accept: "application/json, application/problem+json",
    }),
    body: buffer,
  });
  if (!response.ok) {
    throw await parseErrorResponse(response, "Nhập tệp Excel 2429-BYT thất bại.");
  }
  const json = (await response.json()) as { data?: ImportXlsxResult };
  if (!json.data) {
    throw new ApiError({ status: 500, code: "INTERNAL", detail: "Phản hồi nhập Excel không hợp lệ." });
  }
  return json.data;
}

export const iso2429Api = {
  getCabinet: (year: number) => apiRequest<CabinetResponse>(`/iso2429/cabinets/${year}`),
  getEvidence: (year: number, chapter?: number) =>
    apiRequest<EvidenceDto[]>(
      chapter
        ? `/iso2429/cabinets/${year}/evidence?chapter=${chapter}&include_history=true`
        : `/iso2429/cabinets/${year}/evidence?include_history=true`,
    ),
  getLiveLinks: (year: number) => apiRequest<LiveLinksResponse>(`/iso2429/cabinets/${year}/live-links`),
  patchEvaluation: (
    id: string,
    body: { status: CriterionStatusCode; sub_items_json: SubItemEval[]; comment?: string },
  ) => apiRequest<Record<string, unknown>>(`/iso2429/evaluations/${id}`, { method: "PATCH", body }),
  createEvidence: (body: Record<string, unknown>) =>
    apiRequest<EvidenceDto>("/iso2429/evidence", { method: "POST", body }),
  patchEvidence: (id: string, body: EvidencePatchPayload) =>
    apiRequest<EvidenceDto>(`/iso2429/evidence/${id}`, { method: "PATCH", body }),
  supersedeEvidence: (id: string) =>
    apiRequest<{ id: string; status: string }>(`/iso2429/evidence/${id}/supersede`, { method: "POST" }),
  inheritMultiYear: (year: number) =>
    apiRequest<InheritResult>(`/iso2429/cabinets/${year}/inherit-multi-year`, { method: "POST" }),
  lockCabinet: (year: number) =>
    apiRequest<{ cabinet_id: string; status: string; integrity_hash: string }>(
      `/iso2429/cabinets/${year}/lock`,
      { method: "POST" },
    ),
  verifyCabinet: (year: number) =>
    apiRequest<VerifySnapshotResult>(`/iso2429/cabinets/${year}/verify`, { method: "POST" }),
  reopenCabinet: (year: number, reason: string) =>
    apiRequest<{ cabinet_id: string; status: string }>(`/iso2429/cabinets/${year}/reopen`, {
      method: "POST",
      body: { reason },
    }),
  exportXlsx: (year: number) =>
    downloadBinary(
      `/iso2429/cabinets/${year}/export/xlsx`,
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      `ISO2429_${year}.xlsx`,
    ),
  exportZip: (year: number) =>
    downloadBinary(`/iso2429/cabinets/${year}/export/zip`, "application/zip", `ISO2429_${year}.zip`),
  importXlsx: uploadImportXlsx,
  personnelMatrix: (year: number) =>
    apiRequest<PersonnelMatrixResponse>(`/iso2429/personnel/matrix?year=${year}`),
  createPersonnel: (body: {
    full_name_display: string;
    joined_date: string;
    position_title: string;
    department: string;
  }) => apiRequest<Record<string, unknown>>("/iso2429/personnel", { method: "POST", body }),
  listSurveys: (year: number) => apiRequest<SurveyItem[]>(`/iso2429/surveys?fiscal_year=${year}`),
  listReferrals: () => apiRequest<ReferralLabItem[]>("/iso2429/referral-labs"),
  listRegulatory: () => apiRequest<RegulatoryDocItem[]>("/iso2429/regulatory-docs"),
  listRisks: (year: number) => apiRequest<RiskItem[]>(`/iso2429/risks?year=${year}`),
  createRisk: (body: {
    risk_code: string;
    description: string;
    probability: number;
    severity: number;
    review_year: number;
  }) => apiRequest<RiskItem>("/iso2429/risks", { method: "POST", body }),
  listEnvLogs: (year: number) => apiRequest<EnvLogItem[]>(`/iso2429/env-logs?year=${year}`),
  createEnvLog: (body: {
    fiscal_year: number;
    location_code: string;
    measured_at: string;
    temperature_c?: number;
    humidity_pct?: number;
  }) => apiRequest<EnvLogItem>("/iso2429/env-logs", { method: "POST", body }),
  listSafetyChecks: (year: number) => apiRequest<SafetyCheckItem[]>(`/iso2429/safety-checks?year=${year}`),
};
