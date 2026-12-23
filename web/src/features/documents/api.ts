import { apiRequest } from "@/lib/api";
import type {
  AckListResponse,
  AckResponse,
  ControlledCopyResponse,
  DocumentCreatePayload,
  DocumentDto,
  DocumentListItem,
  DocumentListQuery,
  DocumentUpdatePayload,
  ReindexDocumentResponse,
} from "./types";

function buildQueryString(q: DocumentListQuery): string {
  const params = new URLSearchParams();
  if (q.status) params.set("status", q.status);
  if (q.category) params.set("category", q.category);
  if (q.chapter) params.set("chapter", String(q.chapter));
  if (q.criterion?.trim()) params.set("criterion", q.criterion.trim());
  if (q.q?.trim()) params.set("q", q.q.trim());
  if (q.expiring_soon) params.set("expiring_soon", "true");
  const qs = params.toString();
  return qs ? `?${qs}` : "";
}

export const documentsApi = {
  list: (query: DocumentListQuery) =>
    apiRequest<DocumentListItem[]>(`/documents${buildQueryString(query)}`),
  detail: (id: string) => apiRequest<DocumentListItem>(`/documents/${id}`),
  create: (body: DocumentCreatePayload) =>
    apiRequest<DocumentDto>("/documents", { method: "POST", body }),
  update: (id: string, body: DocumentUpdatePayload) =>
    apiRequest<DocumentDto>(`/documents/${id}`, { method: "PATCH", body }),
  submit: (id: string) =>
    apiRequest<DocumentDto>(`/documents/${id}/submit`, { method: "POST" }),
  publish: (id: string) =>
    apiRequest<DocumentDto>(`/documents/${id}/publish`, { method: "POST" }),
  obsolete: (id: string) =>
    apiRequest<DocumentDto>(`/documents/${id}/obsolete`, { method: "POST" }),
  ack: (id: string) =>
    apiRequest<AckResponse>(`/documents/${id}/ack`, { method: "POST" }),
  acknowledgements: (id: string) =>
    apiRequest<AckListResponse>(`/documents/${id}/acknowledgements`),
  controlledCopy: (id: string) =>
    apiRequest<ControlledCopyResponse>(`/documents/${id}/controlled-copy`),
  reindex: (id: string) =>
    apiRequest<ReindexDocumentResponse>(`/documents/${id}/reindex`, { method: "POST" }),
};
