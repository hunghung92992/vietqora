import type { MeResponse } from "@/lib/types";

export interface QisReport {
  from: string;
  to: string;
  pillars: {
    iqc: Record<string, number | null>;
    eqa: Record<string, number | null>;
    capa: Record<string, number | null>;
    equipment: { reliability?: { uptime_pct?: number | null; mtbf_hours?: number | null; mttr_hours?: number | null }; active_count?: number; overdue_calibration_count?: number };
    inventory: Record<string, number | null>;
    xngtsd_coverage_pct?: number | null;
    alert_sla_on_time_pct?: number | null;
    lis_disconnect_over_5m?: number;
  };
  capa_pareto_5m: Array<{ cause: string; count: number; pct: number; cumulative_pct: number }>;
  iqc_sigma_vs_zscore_correlation: { r: number; strength: string } | null;
  cme: { practice_completions: number; document_acknowledgements: number };
}

export interface ReportCluster {
  id: string;
  label: string;
  modules: string[];
  [key: string]: unknown;
}
export interface ClustersReport { clusters: ReportCluster[]; period: { from: string | null; to: string | null }; include_financial: boolean; }
export interface SavedReport { id: string; report_type: string; period_label: string; sha256: string | null; locked_at: string | null; created_at: string; }
export interface MultiLabReport { labs: Array<{ lab_code: string; pillar_scores: number[]; composite_score: number; rank: number }>; median_score: number; p25_score: number; p75_score: number; }
export interface ManagementReviewRequest { period_label: string; format: "docx" | "xlsx" | "zip"; lock: boolean; }
export type ReportsUser = Pick<MeResponse, "role" | "permission_flags" | "tenant">;
