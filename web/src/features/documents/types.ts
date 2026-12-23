export type DocumentCategory = "SOP" | "FORM" | "POLICY" | "EXTERNAL";
export type DocumentStatus = "DRAFT" | "PENDING" | "ACTIVE" | "OBSOLETE";

export interface DocumentDto {
  id: string;
  doc_code: string;
  title: string;
  category: DocumentCategory;
  version: string;
  status: DocumentStatus;
  effective_date: string | null;
  next_review_date: string | null;
  iso2429_criteria: string[];
  s3_key: string | null;
  sha256: string;
  superseded_by_id: string | null;
  approved_by: string | null;
}

export interface DocumentListItem extends DocumentDto {
  ack_count: number;
  my_acknowledged_at: string | null;
  is_review_due: boolean;
  evidence_file_id?: string | null;
}

export interface DocumentListQuery {
  status?: DocumentStatus | "";
  category?: DocumentCategory | "";
  chapter?: number | null;
  criterion?: string;
  q?: string;
  expiring_soon?: boolean;
}

export interface DocumentCreatePayload {
  doc_code: string;
  title: string;
  category: DocumentCategory;
  version: string;
  effective_date?: string | null;
  next_review_date?: string | null;
  iso2429_criteria: string[];
  evidence_file_id?: string;
  s3_key?: string;
  sha256?: string;
}

export interface DocumentUpdatePayload {
  title?: string;
  effective_date?: string | null;
  next_review_date?: string | null;
  iso2429_criteria?: string[];
  evidence_file_id?: string;
  s3_key?: string;
  sha256?: string;
}

export interface AckResponse {
  acknowledged_at: string;
}

export interface AckItem {
  user_id: string;
  full_name: string;
  employee_code: string | null;
  role: string;
  acknowledged_at: string | null;
}

export interface AckListResponse {
  acknowledged_count: number;
  total_active_users: number;
  items: AckItem[];
}

export interface ControlledCopyResponse {
  watermark_text: string;
  doc_code: string;
  title: string;
  version: string;
  effective_date: string | null;
  sha256: string;
  status: DocumentStatus;
  evidence_file_id: string | null;
  download_url?: string | null;
  expires_in_seconds?: number | null;
}

export interface ReindexDocumentResponse {
  document_id: string;
  indexed_chunks: number;
  source_sha256: string;
  fallback_metadata: boolean;
}
