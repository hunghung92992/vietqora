export type HivEvalStatus = "D" | "K" | "KAD";
export type HivEvidenceScope = "MULTI_YEAR" | "ANNUAL";
export type HivEvidenceStatus = "ACTIVE" | "SUPERSEDED" | "ARCHIVED";
export type HivSourceKind = "EVIDENCE_FILE" | "LIVE_LINK";
export type HivLogType = "SEND_RECEIVE" | "REJECT" | "DISCARD" | "IQC_CT";

export interface HivCabinetDto {
  id: string;
  fiscal_year: number;
  status: "OPEN" | "LOCKED";
  passed_items: number;
  total_items: number;
  integrity_hash: string | null;
  locked_at: string | null;
}

export interface HivDrawerDto {
  drawer_no: number;
  code: string;
  short_title: string;
  title: string;
  legal_ref: string;
  total_items: number;
  passed_items: number;
  evidence_count: number;
}

export interface HivEvaluationDto {
  drawer_no: number;
  item_code: string;
  title: string;
  default_scope: HivEvidenceScope;
  template_hint: string | null;
  status: HivEvalStatus | null;
  comment: string;
  evidence_count: number;
}

export interface HivTemplateItemDto {
  code: string;
  title: string;
  drawer_no: number;
}

export interface HivCabinetView {
  cabinet: HivCabinetDto;
  drawers: HivDrawerDto[];
  evaluations: HivEvaluationDto[];
  templates: HivTemplateItemDto[];
}

export interface HivEvidenceDto {
  id: string;
  drawer_no: number;
  item_code: string;
  related_item_codes: string[];
  evidence_scope: HivEvidenceScope;
  valid_from_year: number;
  valid_to_year: number | null;
  status: HivEvidenceStatus;
  source_kind: HivSourceKind;
  evidence_file_id: string | null;
  live_link_json: Record<string, unknown>;
  file_name_snapshot: string;
  description: string;
  sha256: string;
  created_at: string;
}

export interface HivStrategyPanelDto {
  id: string;
  panel_code: string;
  effective_from: string;
  effective_to: string | null;
  status: "ACTIVE" | "RETIRED";
  sp1_name: string;
  sp1_principle: string;
  sp1_reg_no: string;
  sp2_name: string;
  sp2_principle: string;
  sp2_reg_no: string;
  sp3_name: string;
  sp3_principle: string;
  sp3_reg_no: string;
  algorithm_note: string;
}

export interface HivStorageSlot {
  slot: number;
  code: string;
  date?: string;
  status?: "POS" | "IND" | "NEG" | "EQA";
  note?: string;
}

export interface HivStorageBoxDto {
  id: string;
  freezer_code: string;
  rack_code: string;
  box_code: string;
  temperature_c: string;
  rows_count: number;
  cols_count: number;
  started_date: string;
  ended_date: string | null;
  status: "ACTIVE" | "FULL" | "ARCHIVED";
  slots_json: HivStorageSlot[];
}

export interface HivSpecimenLogDto {
  id: string;
  log_type: HivLogType;
  log_date: string;
  anonymous_code: string;
  reagent_or_unit: string;
  result_summary: string;
  note: string;
}

export interface HivInheritResult {
  cabinet_id: string;
  fiscal_year: number;
  inherited_multi_year: number;
  annual_items_to_refresh: number;
  duplicated_s3_objects: number;
}

export interface HivVerifyResult {
  verified: boolean;
  status: string;
  stored_hash?: string;
  computed_hash?: string;
  reason?: string;
}
