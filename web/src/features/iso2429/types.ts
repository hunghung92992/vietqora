export type CriterionStatusCode = "D" | "MP" | "K" | "KAD";
export type EvidenceScope = "MULTI_YEAR" | "ANNUAL";
export type EvidenceStatus = "ACTIVE" | "SUPERSEDED" | "ARCHIVED" | "MISSING";
export type EvidenceSourceKind = "S3" | "SOP" | "LIVE_LINK";

export interface SubItemEval {
  code: string;
  passed: boolean;
}

export interface ChapterScoreSummary {
  chapter_no: number;
  applied_max: number;
  earned: number;
  percentage: number;
  star1_applied: number;
  star3_applied: number;
  star1_earned: number;
  star3_earned: number;
}

export interface StarGateTrace {
  missing_star1_codes: string[];
  missing_star3_codes: string[];
  downgrade_reason: string | null;
}

export interface CabinetScoreResult {
  chapters: ChapterScoreSummary[];
  applied_max: number;
  earned: number;
  percentage: number;
  level_by_score: string;
  final_level: string;
  star_gate_trace: StarGateTrace;
}

export interface SubItemDefDto {
  code: string;
  title: string;
}

export interface EvaluationSummaryDto {
  id: string;
  chapter_no: number;
  criterion_code: string;
  title: string;
  max_score: number;
  star_level: number;
  status: CriterionStatusCode | null;
  score: number | null;
  comment: string | null;
  sub_items_json: SubItemEval[];
  sub_item_defs: SubItemDefDto[];
}

export interface CabinetResponse {
  id: string;
  fiscal_year: number;
  status: "OPEN" | "LOCKED";
  lab_info_json: Record<string, unknown>;
  total_score: number | null;
  applied_max_score: number | null;
  achieved_level: number | null;
  integrity_hash: string | null;
  locked_at: string | null;
  score: CabinetScoreResult;
  evaluations: EvaluationSummaryDto[];
}

export interface EvidenceDto {
  id: string;
  criterion_code: string;
  chapter_no: number;
  evidence_scope: EvidenceScope;
  fiscal_year: number | null;
  valid_from_year: number;
  valid_until_year: number | null;
  status: EvidenceStatus;
  source_kind: EvidenceSourceKind;
  evidence_file_id: string | null;
  sop_document_id: string | null;
  live_link_json: Record<string, unknown> | null;
  file_name_snapshot: string;
  description: string;
  sub_item_codes: string[];
  mime_type: string | null;
  sha256: string;
  related_criteria?: string[];
}

export interface EvidencePatchPayload {
  file_name_snapshot?: string;
  description?: string;
  sub_item_codes?: string[];
  live_link_json?: Record<string, unknown>;
  status?: "ACTIVE" | "SUPERSEDED" | "ARCHIVED";
  valid_from_year?: number;
  valid_until_year?: number | null;
  related_criteria?: string[];
}

export interface ChapterLiveLinks {
  chapter: string;
  count: number;
  sources: Record<string, number>;
}

export interface LiveLinksResponse {
  fiscal_year: number;
  cabinet_id: string;
  chapters: ChapterLiveLinks[];
  counts: Record<string, number>;
  total_count: number;
}

export interface PersonnelMatrixRow {
  id: string;
  full_name_display: string;
  position_title: string;
  department: string;
  records: Record<string, string>;
  verified_count: number;
  total_required: number;
}

export interface PersonnelMatrixResponse {
  fiscal_year: number;
  personnel: PersonnelMatrixRow[];
  verified_count: number;
  total_required: number;
  completion_pct: number;
}

export interface RiskItem {
  id: string;
  risk_code: string;
  description: string;
  probability: number;
  severity: number;
  risk_score: number;
  review_year: number;
  status: "OPEN" | "MITIGATED" | "ACCEPTED" | "CLOSED";
}

export interface EnvLogItem {
  id: string;
  fiscal_year: number;
  location_code: string;
  measured_at: string;
  temperature_c: number | null;
  humidity_pct: number | null;
}

export interface SafetyCheckItem {
  id: string;
  fiscal_year: number;
  equipment_type: string;
  checked_at: string;
  outcome: "PASS" | "FAIL" | "NA";
  notes: string | null;
}

export interface SurveyItem {
  id: string;
  fiscal_year: number;
  status: "OPEN" | "CLOSED";
  created_at: string;
}

export interface ReferralLabItem {
  id: string;
  code: string;
  display_name: string;
  is_active: boolean;
}

export interface RegulatoryDocItem {
  id: string;
  inventory_item_id: string;
  doc_kind: "LICENSE" | "CO" | "CQ";
  expires_at: string | null;
  is_expiring_soon: boolean;
}

export interface VerifySnapshotResult {
  status: "VALID" | "TAMPERED" | "NOT_LOCKED";
  hash?: string;
  expected?: string;
  actual?: string;
}

export interface InheritResult {
  cabinet_id: string;
  inherited: number;
  annual_missing: number;
  cloned_s3_objects: number;
}

export interface ImportXlsxResult {
  cabinet_id: string;
  fiscal_year: number;
  updated_count: number;
  score: CabinetScoreResult;
}
