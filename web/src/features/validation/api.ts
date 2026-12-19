import { ApiError, apiClient, apiRequest, buildApiUrl, getInMemoryAccessToken, getSuperSessionId } from "@/lib/api";
import { uploadEvidenceFileTwoStep } from "@/lib/file-upload";
import type {
  CommitUploadResponse,
  EvidenceFilesListResponse,
} from "@/lib/types";
import type {
  ComputeStudyRequest,
  ComputeStudyResponse,
  CreateDossierRequest,
  DossierDetailDto,
  DossierListResponse,
  MuPullRequest,
  MuPullResponse,
  ProtocolsCatalogResponse,
  StudyDto,
  UpdateDossierRequest,
  UpdateStudyRequest,
  UpsertStudyRequest,
  ValidationCatalogOptions,
  VerifyHashResponse,
} from "./types";
import type {
  ResetValidationGuideResponse,
  UpdateValidationGuidePayload,
  ValidationProtocolGuideDto,
} from "./guideTypes";

function buildQuery(params: Record<string, string | number | undefined>): string {
  const sp = new URLSearchParams();
  Object.entries(params).forEach(([key, value]) => {
    if (value !== undefined && value !== "") {
      sp.set(key, String(value));
    }
  });
  const text = sp.toString();
  return text ? `?${text}` : "";
}

function filenameFromDisposition(value: string | null, fallback: string): string {
  const match = value?.match(/filename="([^"]+)"/i);
  return match?.[1] || fallback;
}

export async function downloadDossierExport(
  dossierId: string,
  format: "docx" | "xlsx" | "zip",
): Promise<{ blob: Blob; filename: string }> {
  const headers = new Headers({ Accept: "application/octet-stream" });
  const token = getInMemoryAccessToken();
  const superSessionId = getSuperSessionId();
  if (token) headers.set("Authorization", "Bearer " + token);
  if (superSessionId) headers.set("X-Super-Session-Id", superSessionId);
  const response = await fetch(
    buildApiUrl("/validation/dossiers/" + encodeURIComponent(dossierId) + "/export/" + format),
    { credentials: "include", headers },
  );
  if (!response.ok) {
    type ExportProblem = Partial<{
      status: number;
      code: string;
      title: string;
      detail: string;
      type: string;
      trace_id: string;
      errors: unknown;
    }>;
    let problem: ExportProblem | null;
    try {
      problem = (await response.json()) as ExportProblem;
    } catch {
      problem = null;
    }
    throw new ApiError({
      status: problem?.status ?? response.status,
      code: problem?.code ?? "INTERNAL",
      title: problem?.title ?? response.statusText,
      detail: problem?.detail ?? "Yêu cầu xuất báo cáo thất bại với mã HTTP " + response.status + ".",
      type: problem?.type,
      trace_id: problem?.trace_id,
      errors: problem?.errors,
    });
  }
  return {
    blob: await response.blob(),
    filename: filenameFromDisposition(response.headers.get("content-disposition"), "MOD002_dossier." + format),
  };
}

export const validationApi = {
  downloadDossierExport,

  listGuides: (): Promise<ValidationProtocolGuideDto[]> =>
    apiRequest<ValidationProtocolGuideDto[]>("/validation/guides"),

  ensureGuide: (protocolCode: string): Promise<ValidationProtocolGuideDto> =>
    apiRequest<ValidationProtocolGuideDto>(
      `/validation/guides/${encodeURIComponent(protocolCode)}/ensure`,
      { method: "POST" },
    ),

  upsertGuide: (
    protocolCode: string,
    payload: UpdateValidationGuidePayload,
  ): Promise<ValidationProtocolGuideDto> =>
    apiRequest<ValidationProtocolGuideDto>(
      `/validation/guides/${encodeURIComponent(protocolCode)}`,
      { method: "PUT", body: payload },
    ),

  resetGuide: (protocolCode: string): Promise<ResetValidationGuideResponse> =>
    apiRequest<ResetValidationGuideResponse>(
      `/validation/guides/${encodeURIComponent(protocolCode)}`,
      { method: "DELETE" },
    ),

  listProtocols: () =>
    apiRequest<ProtocolsCatalogResponse>("/validation/protocols"),

  listDossiers: (params: {
    status?: string;
    target_type?: string;
    equipment_id?: string;
    test_id?: string;
    inventory_lot_id?: string;
    q?: string;
    limit?: number;
    offset?: number;
  } = {}) =>
    apiRequest<DossierListResponse>(`/validation/dossiers${buildQuery(params)}`),

  createDossier: (body: CreateDossierRequest) =>
    apiRequest<DossierDetailDto>("/validation/dossiers", {
      method: "POST",
      body,
    }),

  getDossier: (id: string) =>
    apiRequest<DossierDetailDto>(`/validation/dossiers/${encodeURIComponent(id)}`),

  updateDossier: (id: string, body: UpdateDossierRequest) =>
    apiRequest<DossierDetailDto>(`/validation/dossiers/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body,
    }),

  computeStudy: (body: ComputeStudyRequest) =>
    apiRequest<ComputeStudyResponse>("/validation/studies/compute", {
      method: "POST",
      body,
    }),

  upsertStudy: (dossierId: string, body: UpsertStudyRequest) =>
    apiRequest<StudyDto>(
      `/validation/dossiers/${encodeURIComponent(dossierId)}/studies`,
      { method: "POST", body },
    ),

  updateStudy: (studyId: string, body: UpdateStudyRequest) =>
    apiRequest<StudyDto>(`/validation/studies/${encodeURIComponent(studyId)}`, {
      method: "PATCH",
      body,
    }),

  deleteStudy: (studyId: string) =>
    apiRequest<{ deleted: boolean; id: string }>(
      `/validation/studies/${encodeURIComponent(studyId)}`,
      { method: "DELETE" },
    ),

  pullMuIqcEqa: (dossierId: string, body: MuPullRequest = {}) =>
    apiRequest<MuPullResponse>(
      `/validation/dossiers/${encodeURIComponent(dossierId)}/mu/pull-iqc-eqa`,
      { method: "POST", body },
    ),

  approveDossier: (
    id: string,
    body: { overall_verdict?: string; notes?: string } = {},
  ) =>
    apiRequest<DossierDetailDto>(
      `/validation/dossiers/${encodeURIComponent(id)}/approve`,
      { method: "POST", body },
    ),

  rejectDossier: (id: string, body: { reason: string }) =>
    apiRequest<DossierDetailDto>(
      `/validation/dossiers/${encodeURIComponent(id)}/reject`,
      { method: "POST", body },
    ),

  lockDossier: (
    id: string,
    body: { overall_verdict?: string; notes?: string } = {},
  ) =>
    apiRequest<DossierDetailDto>(
      `/validation/dossiers/${encodeURIComponent(id)}/lock`,
      { method: "POST", body },
    ),

  reopenDossier: (id: string, body: { reopen_reason: string }) =>
    apiRequest<DossierDetailDto>(
      `/validation/dossiers/${encodeURIComponent(id)}/reopen`,
      { method: "POST", body },
    ),

  verifyHash: (id: string) =>
    apiRequest<VerifyHashResponse>(
      `/validation/dossiers/${encodeURIComponent(id)}/verify-hash`,
    ),

  listCatalogOptions: async (): Promise<ValidationCatalogOptions> => {
    const [eqRes, tests, lots] = await Promise.all([
      apiClient.listEquipment({ status: "ACTIVE" }),
      apiClient.listTestCatalogs({ is_active: true }),
      apiClient.listInventoryLots({ include_empty: false }),
    ]);
    return {
      equipment: eqRes.items.map((item) => ({
        id: item.id,
        code: item.code,
        name: item.name,
      })),
      tests: tests.map((item) => ({
        id: item.id,
        code: item.code,
        name: item.name,
        unit: item.unit,
      })),
      lots: lots.map((lot) => ({
        id: lot.id,
        lot_number: lot.lot_number,
        item_name: lot.item_name,
        qc_status: lot.qc_status,
        expiry_date: lot.expiry_date,
        validation_dossier_id: lot.validation_dossier_id,
      })),
    };
  },

  listEvidenceFiles: (dossierId: string): Promise<EvidenceFilesListResponse> =>
    apiClient.listCommittedFiles("MOD-002", dossierId),

  uploadProtocolEvidence: (
    dossierId: string,
    protocolCode: string,
    file: File,
  ): Promise<CommitUploadResponse> =>
    uploadEvidenceFileTwoStep({
      ownerModule: "MOD-002",
      ownerId: dossierId,
      slotCode: `PROTOCOL_${protocolCode.toUpperCase()}`,
      file,
    }),

  getEvidenceDownloadUrl: (fileId: string) =>
    apiClient.getFileDownloadUrl(fileId),
};
