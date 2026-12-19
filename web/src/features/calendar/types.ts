import type { RoleCode } from "@/lib/types";

export type AlertSource = "EQUIPMENT" | "INVENTORY" | "IQC" | "LIS" | "EQA" | "CAPA_VALIDATION";
export type AlertSeverity = "CRITICAL" | "WARNING" | "INFO" | string;

export interface AlertItem {
  id: string;
  source_module: AlertSource;
  severity: AlertSeverity;
  is_non_dismissible: boolean;
  escalation_level: number;
  occurrence_count: number;
  payload_json: { entity_id?: string; rule_code?: string; message?: string };
  acknowledged_by: string | null;
  resolved_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface AlertListResponse {
  alerts: AlertItem[];
  summary: Record<AlertSource, number>;
  unprocessed_count: number;
}

export interface CalendarEvent {
  id: string;
  title: string;
  event_type: string;
  start_at: string;
  end_at: string | null;
  assignee_id: string | null;
  delegated_to_id: string | null;
  status: string;
}

export interface CalendarInput {
  title: string;
  event_type: string;
  start_at: string;
  end_at?: string | null;
  assignee_id?: string | null;
  delegated_to_id?: string | null;
  status?: string;
}

export interface Handover {
  id: string;
  department: string;
  shift_code: string;
  handover_date: string;
  from_user_id: string;
  to_user_id: string | null;
  hard_locked_snapshot_json: unknown;
  pending_items_json: unknown;
  notes: string | null;
  confirmed_at: string | null;
}

export interface HandoverInput {
  department: string;
  shift_code: string;
  handover_date: string;
  to_user_id?: string | null;
  notes?: string | null;
}

export interface AnnualPlan {
  id: string;
  plan_year: number;
  title: string;
  items_json: unknown;
  status: string;
  approved_by: string | null;
  approved_at: string | null;
  sha256: string | null;
}

export interface PlanInput {
  title: string;
  items_json: unknown;
}

export interface AlertSettings {
  tenant_id: string;
  email_enabled: boolean;
  zalo_oa_enabled: boolean;
  telegram_enabled: boolean;
  email_endpoint: string | null;
  zalo_oa_endpoint: string | null;
  telegram_chat_id: string | null;
  quiet_hours_start_min: number;
  quiet_hours_end_min: number;
  daily_digest_enabled: boolean;
  daily_digest_time_min: number;
  delegations_json: unknown;
}

export interface CalendarPermissions {
  role: RoleCode;
  canWrite: boolean;
  canConfigure: boolean;
  canApprovePlan: boolean;
  isViewer: boolean;
}

export interface DigestAlertItem {
  id: string;
  source: string;
  severity: string;
  message: string;
  occurrence_count?: number;
}

export interface DigestPreview {
  tenant_id?: string;
  date_vn?: string;
  source_counts?: Record<string, number>;
  alerts?: DigestAlertItem[];
  handover_summaries?: string[];
}
