export type DashboardRoleGroup = "ADMIN_QA_TK" | "LAB_STAFF" | "VIEWER";

export interface DashboardSummary {
  role_group: DashboardRoleGroup;
  iqc: { runs_today: number; open_violations: number; hard_locked_equipment: number };
  eqa: { open_rounds: number; pass_rate_pct: number | null };
  capa: { open_tickets: number; overdue_tickets: number };
  equipment: { active: number; broken_or_maintenance: number; overdue_calibration: number };
  inventory: {
    expiring_lots: number;
    expired_lots: number;
    expiring_qc_lots: number;
    expired_qc_lots: number;
    inventory_value_vnd?: number;
  };
  validation: { draft_review: number; locked: number };
  alerts: { open: number; unacknowledged: number; events_next_7_days: number };
  query_ms: number;
}

export interface DashboardViewProps {
  summary: DashboardSummary;
  organization: string;
}
