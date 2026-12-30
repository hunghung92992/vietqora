export type ModuleCode = "MOD-005" | "MOD-006" | "MOD-007" | "MOD-008" | "MOD-009" | "MOD-010";
export type KnowledgeScope = "ALL" | "GLOBAL" | "LAB";
export type KnowledgeStatus = "DRAFT" | "PENDING" | "PUBLISHED" | "ARCHIVED";
export interface SimulationHotspot {
    id: string;
    label: string;
    description: string;
    position: [number, number, number];
}
export interface KnowledgeItem {
    id: string;
    tenant_id: string | null;
    module_code: ModuleCode;
    title: string;
    slug: string;
    status: KnowledgeStatus;
    is_pinned: boolean;
    require_ack: boolean;
    content_json: Record<string, unknown>;
    published_at: string | null;
    updated_at: string;
    thumbnail_url?: string | null;
}
export interface KnowledgeDetail {
    item: KnowledgeItem;
    evidence_files: EvidenceFile[];
    recent_practice: PracticeRecord[];
}
export interface EvidenceFile {
    id: string;
    file_name: string;
    mime_type: string;
    file_size_bytes: number;
    sha256: string;
    uploaded_at: string;
    preview_url?: string | null;
}
export interface PracticeRecord {
    id: string;
    score_pct: number;
    completed_at: string;
}
export interface KnowledgeSummary {
    published: Array<{
        module_code: ModuleCode;
        published_count: number;
    }>;
    cme: {
        completed: number;
        average_score_pct: number | null;
    };
}
export interface LabSummary {
    module_code: ModuleCode;
    completed: number;
    eligible_users: number;
    completion_pct: number;
    average_score_pct: number | null;
}
export interface KnowledgeModuleConfig {
    code: ModuleCode;
    path: string;
    title: string;
    shortTitle: string;
    icon: string;
    filters: string[];
    contentTemplate: Record<string, unknown>;
}
