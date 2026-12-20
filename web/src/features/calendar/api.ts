import { apiRequest, downloadBinaryFile } from "@/lib/api";
import type {
  AlertItem, AlertListResponse, AlertSettings, AnnualPlan, CalendarEvent, CalendarInput,
  DigestPreview, Handover, HandoverInput, PlanInput,
} from "./types";

const query = (params: Record<string, string | boolean | undefined>) => {
  const values = new URLSearchParams();
  Object.entries(params).forEach(([key, value]) => {
    if (value !== undefined && value !== "") values.set(key, String(value));
  });
  const text = values.toString();
  return text ? `?${text}` : "";
};

export const calendarApi = {
  listAlerts: (params: { source_module?: string; severity?: string; open_only?: boolean } = {}) =>
    apiRequest<AlertListResponse>(`/alerts${query(params)}`),
  syncAlerts: () => apiRequest<{ synced: number; auto_resolved: number }>("/alerts/sync", { method: "POST" }),
  acknowledgeAlert: (id: string) => apiRequest<{ id: string; acknowledged: boolean }>(`/alerts/${encodeURIComponent(id)}/acknowledge`, { method: "POST" }),
  resolveAlert: (id: string) => apiRequest<{ id: string; resolved: boolean }>(`/alerts/${encodeURIComponent(id)}/resolve`, { method: "POST" }),
  digestPreview: () => apiRequest<DigestPreview>("/alerts/digest-preview"),
  getSettings: () => apiRequest<AlertSettings>("/alerts/settings"),
  updateSettings: (body: Omit<AlertSettings, "tenant_id">) => apiRequest<{ tenant_id: string }>("/alerts/settings", { method: "PUT", body }),
  listEvents: () => apiRequest<CalendarEvent[]>("/calendar/events"),
  createEvent: (body: CalendarInput) => apiRequest<{ id: string }>("/calendar/events", { method: "POST", body }),
  updateEvent: (id: string, body: CalendarInput) => apiRequest<{ id: string }>(`/calendar/events/${encodeURIComponent(id)}`, { method: "PATCH", body }),
  deleteEvent: (id: string) => apiRequest<{ deleted: boolean }>(`/calendar/events/${encodeURIComponent(id)}`, { method: "DELETE" }),
  downloadIcs: () => downloadBinaryFile("/calendar/events.ics", "calendar.ics"),
  listHandovers: () => apiRequest<Handover[]>("/shift-handovers"),
  createHandover: (body: HandoverInput) => apiRequest<{ id: string; hard_locked_snapshot_json: unknown; pending_items_json: unknown }>("/shift-handovers", { method: "POST", body }),
  confirmHandover: (id: string) => apiRequest<{ id: string; confirmed: boolean }>(`/shift-handovers/${encodeURIComponent(id)}/confirm`, { method: "POST" }),
  listPlans: () => apiRequest<AnnualPlan[]>("/calendar/annual-plans"),
  savePlan: (year: number, body: PlanInput) => apiRequest<{ id: string; plan_year: number }>(`/calendar/annual-plans/${year}`, { method: "PUT", body }),
  approvePlan: (year: number) => apiRequest<{ id: string; status: "LOCKED"; sha256: string }>(`/calendar/annual-plans/${year}/approve`, { method: "POST" }),
  downloadAnnualPlan: (year: number, format: "docx" | "xlsx") => downloadBinaryFile(`/calendar/annual-plans/${year}/export?format=${format}`, `annual-plan-${year}.${format}`),
  downloadMonthlyCalendar: (year: number, month: number) => downloadBinaryFile(`/calendar/monthly/export?year=${year}&month=${month}`, `calendar-${year}-${String(month).padStart(2, "0")}.docx`),
};

export type AlertAction = (item: AlertItem) => Promise<unknown>;
