import type { SimulationHotspot } from "./types";

export function normalizeVietnamese(value: string): string {
  return value.normalize("NFD").replace(/[đĐ]/g, "d").replace(/[\u0300-\u036f]/g, "").toLocaleLowerCase("vi");
}

export function slugifyVietnamese(value: string): string {
  return normalizeVietnamese(value).replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
}

export function isSafeMediaUrl(raw: string): boolean {
  if (!raw.trim()) return false;
  try {
    const parsed = new URL(raw);
    return parsed.protocol === "https:" || (parsed.protocol === "http:"
      && (parsed.hostname === "127.0.0.1" || parsed.hostname === "localhost"));
  } catch {
    return false;
  }
}

export function hasQuizQuestions(content: Record<string, unknown>): boolean {
  return Array.isArray(content.quiz) && content.quiz.length > 0;
}

export function parseHotspots(raw: unknown): SimulationHotspot[] {
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((entry): SimulationHotspot[] => {
    if (!entry || typeof entry !== "object") return [];
    const value = entry as Record<string, unknown>;
    const position = value.position;
    if (typeof value.id !== "string" || !value.id.trim()
      || typeof value.label !== "string" || typeof value.description !== "string"
      || !Array.isArray(position) || position.length !== 3
      || !position.every(point => typeof point === "number" && Number.isFinite(point))) return [];
    return [{ id: value.id, label: value.label, description: value.description,
      position: [position[0], position[1], position[2]] }];
  });
}

function trimmedString(value: unknown): string {
  return typeof value === "string" ? value.trim() : "";
}

export function resolveKnowledgeThumbnailUrl(item: {
  thumbnail_url?: string | null;
  content_json: Record<string, unknown>;
}): string | null {
  const attached = trimmedString(item.thumbnail_url);
  if (attached && isSafeMediaUrl(attached)) return attached;
  const candidate =
    trimmedString(item.content_json.thumbnail_url)
    || trimmedString(item.content_json.cover_url)
    || trimmedString(item.content_json.image_url);
  return candidate && isSafeMediaUrl(candidate) ? candidate : null;
}

const DEFAULT_MORPHOLOGY_HINT = "Quan sát hình thái và đối chiếu chẩn đoán phân biệt.";

export function formatMorphologyHint(raw: unknown): string {
  if (typeof raw === "string") {
    return raw.trim() || DEFAULT_MORPHOLOGY_HINT;
  }
  if (raw && typeof raw === "object") {
    const obj = raw as Record<string, unknown>;
    const labels: Array<[string, string]> = [
      ["nhận_dạng", "Nhận dạng"],
      ["nhan_dang", "Nhận dạng"],
      ["de_nham", "Dễ nhầm"],
      ["can_cu", "Căn cứ"],
    ];
    const parts = labels
      .map(([key, label]) => {
        const val = trimmedString(obj[key]);
        return val ? `${label}: ${val}` : "";
      })
      .filter(Boolean);
    if (parts.length > 0) return parts.join(" · ");
  }
  return DEFAULT_MORPHOLOGY_HINT;
}
