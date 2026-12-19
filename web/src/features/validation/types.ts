import type { PermissionFlag, RoleCode } from "@/lib/types";
export type {
  ResetValidationGuideResponse,
  UpdateValidationGuidePayload,
  ValidationGuideVideoSource,
  ValidationProtocolGuideDto,
} from "./guideTypes";

export type ProtocolGroupCode = "CORE_A" | "EXTENDED_B" | "REAGENT_C";

export type CoreProtocolCode =
  | "EP15_A3"
  | "ISO_20914_MU"
  | "EP06_ED2"
  | "EP28_A3C"
  | "EP17_A2"
  | "EP12_ED3"
  | "EP09C"
  | "EP26_ED2";

export type DossierStatus = "DRAFT" | "REVIEW" | "APPROVED" | "REJECTED" | "LOCKED";
export type DossierTargetType = "METHOD" | "REAGENT_LOT" | "CONSUMABLE";
export type VerdictCode = "PASS" | "FAIL" | "CONDITIONAL" | "PENDING";

export interface ValidationPermissions {
  role: RoleCode;
  isViewer: boolean;
  isSimplified: boolean;
  canWrite: boolean;
  canApproveOrLock: boolean;
  canReopen: boolean;
  canEditGuides: boolean;
  flags: PermissionFlag[];
}


export interface ProtocolCatalogItem {
  code: string;
  version: string;
  group: ProtocolGroupCode;
  name_vi: string;
  standard_ref: string;
  description_vi: string;
  sample_payload: Record<string, unknown>;
}

export interface DossierTemplateItem {
  code: string;
  name_vi: string;
  target_type: DossierTargetType;
  description_vi: string;
  suggested_protocols: string[];
}

export interface ProtocolsCatalogResponse {
  engine_version: string;
  protocols: ProtocolCatalogItem[];
  templates: DossierTemplateItem[];
}

export interface LinkedRefSummary {
  id: string;
  code: string;
  name: string;
  extra?: string | null;
}

export interface DossierSummaryDto {
  id: string;
  dossier_code: string;
  target_type: DossierTargetType;
  title: string;
  template_code: string | null;
  equipment_id: string | null;
  test_id: string | null;
  inventory_lot_id: string | null;
  status: DossierStatus;
  overall_verdict: VerdictCode | null;
  integrity_hash: string | null;
  capa_ticket_id: string | null;
  study_count: number;
  has_sample_data: boolean;
  evidence_count: number;
  approved_by: string | null;
  approved_at: string | null;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface DossierListResponse {
  items: DossierSummaryDto[];
  total: number;
  limit: number;
  offset: number;
}

export interface StudyDto {
  id: string;
  dossier_id: string;
  protocol_code: string;
  protocol_version: string;
  engine_version: string | null;
  display_order: number;
  is_sample_data: boolean;
  input_payload: Record<string, unknown>;
  result_payload: Record<string, unknown>;
  cross_links_json: Record<string, unknown>;
  verdict: VerdictCode | null;
  created_at: string;
  updated_at: string;
}

export interface DossierDetailDto {
  id: string;
  dossier_code: string;
  target_type: DossierTargetType;
  title: string;
  notes: string | null;
  reopen_reason: string | null;
  template_code: string | null;
  equipment_id: string | null;
  test_id: string | null;
  inventory_lot_id: string | null;
  capa_ticket_id: string | null;
  status: DossierStatus;
  overall_verdict: VerdictCode | null;
  integrity_hash: string | null;
  approved_by: string | null;
  approved_at: string | null;
  created_by: string | null;
  created_at: string;
  updated_at: string;
  has_sample_data: boolean;
  evidence_count: number;
  equipment: LinkedRefSummary | null;
  test: LinkedRefSummary | null;
  inventory_lot: LinkedRefSummary | null;
  capa_ticket: LinkedRefSummary | null;
  studies: StudyDto[];
}

export interface CreateDossierRequest {
  dossier_code: string;
  target_type: DossierTargetType;
  title?: string;
  notes?: string | null;
  template_code?: string | null;
  equipment_id?: string | null;
  test_id?: string | null;
  inventory_lot_id?: string | null;
}

export interface UpdateDossierRequest {
  title?: string;
  notes?: string | null;
  template_code?: string | null;
  equipment_id?: string | null;
  test_id?: string | null;
  inventory_lot_id?: string | null;
  status?: "DRAFT" | "REVIEW";
}

export interface ComputeStudyRequest {
  protocol_code: string;
  input_payload: Record<string, unknown>;
}

export interface ComputeStudyResponse {
  protocol_code: string;
  protocol_version: string;
  engine_version: string;
  verdict: VerdictCode | null;
  result_payload: Record<string, unknown>;
}

export interface UpsertStudyRequest {
  protocol_code: string;
  is_sample_data: boolean;
  input_payload: Record<string, unknown>;
  cross_links_json?: Record<string, unknown>;
  display_order?: number;
  run_compute: boolean;
}

export interface UpdateStudyRequest {
  is_sample_data?: boolean;
  input_payload?: Record<string, unknown>;
  cross_links_json?: Record<string, unknown>;
  display_order?: number;
  run_compute?: boolean;
}

export interface MuPullRequest {
  test_id?: string | null;
  equipment_id?: string | null;
  from_date?: string | null;
  to_date?: string | null;
  unit_mode?: "ABSOLUTE" | "PERCENT";
}

export interface IqcLotGroupDto {
  qc_lot_id: string;
  lot_number: string;
  level_no: number;
  n: number;
  mean: number | null;
  sd: number | null;
  cv_pct: number | null;
}

export interface EqaBiasSourceDto {
  result_id: string;
  round_id: string;
  round_code: string;
  phase: string;
  sample_code: string;
  peer_tier: string;
  equipment_id: string | null;
  lab_value: number | null;
  reference_value: number | null;
  bias_abs: number | null;
  bias_pct: number | null;
  u_bias: number | null;
}

export interface MuPullResponse {
  dossier_id: string;
  test_id: string;
  equipment_id: string | null;
  from_date: string;
  to_date: string;
  unit_mode: "ABSOLUTE" | "PERCENT";
  u_rw: number | null;
  u_rw_abs: number | null;
  u_rw_pct: number | null;
  iqc_n_points: number;
  iqc_groups: IqcLotGroupDto[];
  u_bias: number;
  u_bias_abs: number;
  u_bias_pct: number;
  eqa_n_points: number;
  eqa_sources: EqaBiasSourceDto[];
  excluded_void_eqa_rounds: boolean;
  warnings: string[];
  suggested_mu_input: Record<string, unknown>;
}

export interface VerifyHashResponse {
  dossier_id: string;
  status: DossierStatus;
  valid: boolean;
  stored_hash: string | null;
  computed_hash: string;
  study_count: number;
  evidence_count: number;
}

export interface ValidationCatalogOptions {
  equipment: Array<{ id: string; code: string; name: string }>;
  tests: Array<{ id: string; code: string; name: string; unit: string | null }>;
  lots: Array<{
    id: string;
    lot_number: string;
    item_name: string;
    qc_status: string;
    expiry_date: string;
    validation_dossier_id: string | null;
  }>;
}

export interface ProtocolResultEnvelope {
  protocol_code?: string;
  protocol_version?: string;
  engine_version?: string;
  verdict?: VerdictCode;
  warnings: string[];
  metrics: Record<string, unknown>;
}
