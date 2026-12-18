import { apiClient, apiRequest, downloadBinaryFile } from "@/lib/api";
import type {
  CreateEqaCapaRequest,
  CreateProgramRequest,
  CreateResultRequest,
  CreateRoundRequest,
  EqaAssigneeOption,
  EqaCapaLink,
  EqaChartPayload,
  EqaProgram,
  EqaResult,
  EqaRound,
  EqaStatistics,
  LifecycleReasonRequest,
  LockRoundRequest,
  PeerTier,
  UpdateProgramRequest,
  UpdateResultRequest,
  EqaCatalogOption,
} from "./types";
import type { EquipmentDto, TestCatalogDto } from "@/lib/types";

const query = (params: Record<string, string | boolean | undefined>) => {
  const values = new URLSearchParams();
  Object.entries(params).forEach(([key, value]) => {
    if (value !== undefined && value !== "") values.set(key, String(value));
  });
  const text = values.toString();
  return text ? `?${text}` : "";
};

export const eqaApi = {
  listCatalogs: async (): Promise<{ tests: EqaCatalogOption[]; equipment: EqaCatalogOption[] }> => {
    const [tests, equipment] = await Promise.all([
      apiClient.listTestCatalogs({ is_active: true }),
      apiClient.listEquipment({ status: "ACTIVE" }),
    ]);
    return {
      tests: tests.map((item: TestCatalogDto) => ({
        id: item.id,
        code: item.code,
        name: item.name,
        unit: item.unit,
      })),
      equipment: equipment.items.map((item: EquipmentDto) => ({
        id: item.id,
        code: item.code,
        name: item.name,
      })),
    };
  },
  listAssignees: () => apiRequest<EqaAssigneeOption[]>("/eqa/assignees"),
  listPrograms: (params: { active?: boolean; department?: string; q?: string } = {}) =>
    apiRequest<EqaProgram[]>(`/eqa/programs${query(params)}`),
  createProgram: (body: CreateProgramRequest) =>
    apiRequest<EqaProgram>("/eqa/programs", { method: "POST", body }),
  updateProgram: (id: string, body: UpdateProgramRequest) =>
    apiRequest<EqaProgram>(`/eqa/programs/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body,
    }),
  listRounds: (
    params: {
      program_id?: string;
      phase?: string;
      include_void?: boolean;
      assigned_to?: string;
      unassigned?: boolean;
    } = {},
  ) => apiRequest<EqaRound[]>(`/eqa/rounds${query(params)}`),
  getRound: (id: string) => apiRequest<EqaRound>(`/eqa/rounds/${encodeURIComponent(id)}`),
  createRound: (body: CreateRoundRequest) =>
    apiRequest<EqaRound>("/eqa/rounds", { method: "POST", body }),
  updateRoundAssignee: (roundId: string, assignedTo: string | null) =>
    apiRequest<EqaRound>(`/eqa/rounds/${encodeURIComponent(roundId)}/assignee`, {
      method: "PATCH",
      body: { assigned_to: assignedTo },
    }),
  listResults: (
    roundId: string,
    params: { sample_code?: string; test_id?: string; peer_tier?: PeerTier } = {},
  ) =>
    apiRequest<EqaResult[]>(
      `/eqa/rounds/${encodeURIComponent(roundId)}/results${query(params)}`,
    ),
  createResult: (roundId: string, body: CreateResultRequest) =>
    apiRequest<EqaResult>(`/eqa/rounds/${encodeURIComponent(roundId)}/results`, {
      method: "POST",
      body,
    }),
  updateResult: (id: string, body: UpdateResultRequest) =>
    apiRequest<EqaResult>(`/eqa/results/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body,
    }),
  getCapaLink: (id: string) =>
    apiRequest<EqaCapaLink>(`/eqa/results/${encodeURIComponent(id)}/capa`),
  createCapa: (id: string, body: CreateEqaCapaRequest) =>
    apiRequest<EqaCapaLink>(`/eqa/results/${encodeURIComponent(id)}/capa`, {
      method: "POST",
      body,
    }),
  getStatistics: (id: string) =>
    apiRequest<EqaStatistics>(`/eqa/rounds/${encodeURIComponent(id)}/statistics`),
  getReviewForm: (id: string) =>
    apiRequest<Record<string, unknown>>(
      `/eqa/rounds/${encodeURIComponent(id)}/review-form`,
    ),
  getMuBias: (id: string) =>
    apiRequest<Record<string, unknown>>(
      `/eqa/results/${encodeURIComponent(id)}/mu-bias`,
    ),
  getCharts: (id: string, params: Record<string, string | undefined> = {}) =>
    apiRequest<EqaChartPayload>(
      `/eqa/rounds/${encodeURIComponent(id)}/charts${query(params)}`,
    ),
  moveToEvaluation: (id: string, review_form_json?: Record<string, unknown>) =>
    apiRequest<EqaRound>(`/eqa/rounds/${encodeURIComponent(id)}/phase-b`, {
      method: "POST",
      body: review_form_json ? { review_form_json } : {},
    }),
  lockRound: (id: string, body: LockRoundRequest) =>
    apiRequest<EqaRound>(`/eqa/rounds/${encodeURIComponent(id)}/lock`, {
      method: "POST",
      body,
    }),
  voidRound: (id: string, body: LifecycleReasonRequest) =>
    apiRequest<EqaRound>(`/eqa/rounds/${encodeURIComponent(id)}/void`, {
      method: "POST",
      body,
    }),
  reopenRound: (id: string, body: LifecycleReasonRequest) =>
    apiRequest<EqaRound>(`/eqa/rounds/${encodeURIComponent(id)}/reopen`, {
      method: "POST",
      body,
    }),
  exportAnnualPlanDocx: (year: number) =>
    downloadBinaryFile(
      `/eqa/plans/${year}/export/docx`,
      `ke-hoach-ngoai-kiem-nam-${year}.docx`,
    ),
  exportRoundReviewDocx: (id: string, roundCode?: string) =>
    downloadBinaryFile(
      `/eqa/rounds/${encodeURIComponent(id)}/export/review-docx`,
      `phieu-xem-xet-eqa-${roundCode ?? id.slice(0, 8)}.docx`,
    ),
};
