import type { PermissionFlag, RoleCode } from "@/lib/types";

export type EqaPhase = "PHASE_A_SUBMIT" | "PHASE_B_EVAL" | "LOCKED" | "VOID";
export type AssessmentType = "QUANT" | "SEMI_QUANT" | "QUAL";
export type PeerTier = "ALL_METHODS" | "SAME_INSTRUMENT";
export type EqaVerdict = "PASS" | "WARNING" | "FAIL" | string;

export interface EqaAssigneeOption {
  id: string;
  full_name: string;
  employee_code: string | null;
  role: RoleCode | string;
}

export interface EqaProgram {
  id: string;
  provider_name: string;
  program_name: string;
  department: string | null;
  stat_method: string;
  program_code: string | null;
  cycle_year: number | null;
  plan_meta_json: Record<string, unknown>;
  ocr_template_json: Record<string, unknown> | null;
  is_active: boolean;
}

export interface EqaRound {
  id: string;
  program_id: string;
  round_code: string;
  program_name: string;
  phase: EqaPhase;
  received_date: string | null;
  analyzed_date: string | null;
  report_received_date: string | null;
  due_date: string;
  sample_count: number;
  fail_count: number;
  integrity_hash: string | null;
  excluded_from_statistics: boolean;
  assigned_to: string | null;
  assigned_to_name: string | null;
  assigned_to_code: string | null;
  assigned_by: string | null;
  assigned_by_name: string | null;
  assigned_at: string | null;
}

export interface EqaResult {
  id: string;
  round_id: string;
  test_id: string;
  equipment_id: string | null;
  sample_code: string;
  assessment_type: AssessmentType;
  peer_tier: PeerTier;
  lab_value: number | null;
  peer_mean: number | null;
  peer_sd: number | null;
  z_score: number | null;
  sdi: number | null;
  bias_pct: number | null;
  en_score: number | null;
  verdict: EqaVerdict | null;
  is_assessable: boolean;
  assigned_value: number | null;
  u_lab: number | null;
  u_ref: number | null;
  qualitative_expected: string | null;
  qualitative_reported: string | null;
  semi_quant_lab: number | null;
  semi_quant_peer: number | null;
  unit: string | null;
  note: string | null;
  capa_ticket_id: string | null;
  excluded_from_statistics: boolean;
}

export interface EqaCatalogOption {
  id: string;
  code: string;
  name: string;
  unit?: string | null;
}

export interface EqaCapaLink {
  linked: boolean;
  capa_id: string | null;
  ticket_code: string | null;
  source_ref_id: string | null;
}

export interface EqaPeerGroupSummary {
  peer_tier: PeerTier;
  sample_code: string;
  result_count: number;
  fail_count: number;
}

export interface EqaStatistics {
  round_id: string;
  results: EqaResult[];
  peer_groups: EqaPeerGroupSummary[];
  fail_count: number;
  warning_count: number;
  excluded_void_rounds: boolean;
}

export interface EqaChartPayload {
  series?: Array<Record<string, unknown>>;
  trend_hits?: Array<Record<string, unknown>>;
  [key: string]: unknown;
}

export interface CreateProgramRequest {
  provider_name: string;
  program_name: string;
  department?: string;
  stat_method?: string;
  program_code?: string;
  cycle_year?: number;
  plan_meta_json: Record<string, unknown>;
  ocr_template_json?: Record<string, unknown>;
  is_active?: boolean;
}

export interface UpdateProgramRequest {
  provider_name?: string;
  program_name?: string;
  department?: string | null;
  stat_method?: string;
  program_code?: string | null;
  cycle_year?: number | null;
  plan_meta_json?: Record<string, unknown>;
  ocr_template_json?: Record<string, unknown> | null;
  is_active?: boolean;
}

export interface CreateRoundRequest {
  program_id: string;
  round_code: string;
  due_date: string;
  received_date?: string;
  analyzed_date?: string;
  report_received_date?: string;
  review_form_json?: Record<string, unknown>;
  assigned_to?: string | null;
}

export interface CreateResultRequest {
  test_id: string;
  equipment_id?: string;
  sample_code?: string;
  assessment_type?: AssessmentType;
  peer_tier?: PeerTier;
  lab_value?: number;
  peer_mean?: number;
  peer_sd?: number;
  assigned_value?: number;
  u_lab?: number;
  u_ref?: number;
  qualitative_expected?: string;
  qualitative_reported?: string;
  semi_quant_lab?: number;
  semi_quant_peer?: number;
  unit?: string;
  note?: string;
}

export interface UpdateResultRequest {
  lab_value?: number;
  peer_mean?: number;
  peer_sd?: number;
  assigned_value?: number;
  u_lab?: number;
  u_ref?: number;
  qualitative_expected?: string;
  qualitative_reported?: string;
  semi_quant_lab?: number;
  semi_quant_peer?: number;
  unit?: string;
  note?: string;
}

export interface CreateEqaCapaRequest {
  reason: string;
  risk_level?: "LOW" | "MEDIUM" | "HIGH" | "CRITICAL";
}

export interface LifecycleReasonRequest {
  reason: string;
}

export interface LockRoundRequest {
  approval_note?: string;
  expected_sha256?: string;
}

export interface EqaPermissions {
  role: RoleCode;
  canManagePrograms: boolean;
  canAssign: boolean;
  canWriteResults: boolean;
  canApproveOrVoid: boolean;
  canReopen: boolean;
  isViewer: boolean;
  flags: PermissionFlag[];
}
