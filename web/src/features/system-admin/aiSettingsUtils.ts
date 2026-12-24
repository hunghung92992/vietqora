import type { AiMode, AiProviderKind } from "./aiSettingsApi";

export interface AiPresetMeta {
  label: string;
  badge: string;
  base_url: string;
  model: string;
  models: string[];
  kind: AiProviderKind;
  key_url?: string;
  cta_label?: string;
  steps: [string, string];
}

export const PRESET_DEFAULTS: Record<string, AiPresetMeta> = {
  gemini: {
    label: "Google Gemini",
    badge: "Miễn phí",
    base_url: "https://generativelanguage.googleapis.com/v1beta",
    model: "gemini-4-helium",
    models: [
      "gemini-4-helium",
      "gemini-4-hydrogen",
      "gemini-3.8-flash",
      "gemini-3.5-flash",
      "gemini-3.5-flash-lite",
      "gemini-flash-latest",
      "gemini-2.5-flash",
    ],
    kind: "gemini",
    key_url: "https://aistudio.google.com/app/apikey",
    cta_label: "Lấy khóa Google Gemini (Miễn phí)",
    steps: [
      "Dán API Key Google Gemini từ AI Studio vào ô bên dưới — hệ thống sẽ tự tải toàn bộ danh sách model mới nhất trực tiếp từ Google theo tài khoản của bạn.",
      "Chọn model Gemini mong muốn trong danh sách trực tiếp rồi bấm Lưu cấu hình để lưu mã hóa và kiểm tra kết nối ngay.",
    ],
  },
  groq: {
    label: "Groq (Llama 3.3)",
    badge: "Miễn phí · Rất nhanh",
    base_url: "https://api.groq.com/openai/v1",
    model: "llama-3.3-70b-versatile",
    models: [
      "llama-3.3-70b-versatile",
      "llama-3.1-8b-instant",
      "meta-llama/llama-4-scout-17b-16e-instruct",
      "qwen/qwen3-32b",
    ],
    kind: "openai_compatible",
    key_url: "https://console.groq.com/keys",
    cta_label: "Lấy khóa Groq (Miễn phí)",
    steps: [
      "Mở Groq Console, đăng nhập Google/GitHub và chọn Create API Key.",
      "Dán khóa vào ô bên dưới, bấm 'Tải danh sách model mới nhất' nếu muốn đổi model rồi bấm Lưu cấu hình.",
    ],
  },
  openrouter: {
    label: "OpenRouter",
    badge: "Nhiều model miễn phí",
    base_url: "https://openrouter.ai/api/v1",
    model: "openrouter/free",
    models: [
      "openrouter/free",
      "google/gemini-2.5-flash",
      "openai/gpt-4o-mini",
      "deepseek/deepseek-chat",
      "anthropic/claude-3.5-haiku",
    ],
    kind: "openai_compatible",
    key_url: "https://openrouter.ai/keys",
    cta_label: "Mở trang lấy khóa OpenRouter",
    steps: [
      "Mở OpenRouter Keys (hoặc chọn chế độ Đăng nhập OpenRouter 1-chạm ở trên).",
      "Chọn model dạng vendor/model (dùng openrouter/free nếu chưa nạp credit), dán khóa và lưu.",
    ],
  },
  deepseek: {
    label: "DeepSeek",
    badge: "Chi phí thấp",
    base_url: "https://api.deepseek.com/v1",
    model: "deepseek-chat",
    models: ["deepseek-chat", "deepseek-reasoner"],
    kind: "openai_compatible",
    key_url: "https://platform.deepseek.com/api_keys",
    cta_label: "Mở trang lấy khóa DeepSeek",
    steps: [
      "Đăng nhập DeepSeek Platform và tạo API Key mới.",
      "Dán khóa vào ô bên dưới rồi bấm Lưu cấu hình để tự động kiểm tra kết nối.",
    ],
  },
  openai: {
    label: "OpenAI (GPT-4o)",
    badge: "Trả phí theo lượt",
    base_url: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
    models: ["gpt-4o-mini", "gpt-4.1-mini", "gpt-4o"],
    kind: "openai_compatible",
    key_url: "https://platform.openai.com/api-keys",
    cta_label: "Mở trang lấy khóa OpenAI",
    steps: [
      "Đăng nhập OpenAI Platform và tạo Secret Key cho phòng xét nghiệm.",
      "Dán khóa vào ô bên dưới rồi bấm Lưu cấu hình — khóa chỉ lưu dạng mã hóa trên máy chủ.",
    ],
  },
  custom_openai: {
    label: "Ollama / vLLM nội bộ",
    badge: "Tự vận hành",
    base_url: "",
    model: "",
    models: [],
    kind: "openai_compatible",
    steps: [
      "Nhập địa chỉ Base URL chuẩn OpenAI-compatible (HTTPS hoặc localhost nội bộ) và tên model.",
      "Nhập khóa truy cập gateway (hoặc token nội bộ) rồi bấm Lưu cấu hình để kiểm tra.",
    ],
  },
};

export const OPENROUTER_MODEL_OPTIONS: { id: string; label: string }[] = [
  { id: "openrouter/free", label: "openrouter/free (Miễn phí tự động)" },
  { id: "google/gemini-2.5-flash", label: "google/gemini-2.5-flash" },
  { id: "openai/gpt-4o-mini", label: "openai/gpt-4o-mini" },
  { id: "deepseek/deepseek-chat", label: "deepseek/deepseek-chat" },
  { id: "anthropic/claude-3.5-haiku", label: "anthropic/claude-3.5-haiku" },
];

export const MODE_LABELS: Record<AiMode, string> = {
  SYSTEM_DEFAULT: "Mặc định hệ thống",
  DISABLED: "Tắt Trợ lý AI",
  LAB_API_KEY: "Kết nối AI riêng (Gemini / Groq / OpenAI / DeepSeek / Nội bộ)",
  OPENROUTER_OAUTH: "Đăng nhập tài khoản OpenRouter (1-chạm)",
};

export function validateModel(value: string): string | null {
  const model = value.trim();
  return model.length < 1 || model.length > 128 ? "Tên model cần từ 1 đến 128 ký tự." : null;
}

export function validateQuota(value: number): string | null {
  return Number.isInteger(value) && value >= 1 && value <= 100000
    ? null
    : "Giới hạn phải từ 1 đến 100.000 lượt/ngày.";
}

export function validateBaseUrl(value: string): string | null {
  try {
    const url = new URL(value.trim());
    if (url.username || url.password || !url.hostname) {
      return "Nhập URL hợp lệ, không kèm thông tin đăng nhập.";
    }
    if (url.protocol === "https:") return null;
    if (url.protocol === "http:" && (url.hostname === "localhost" || url.hostname === "127.0.0.1")) {
      return null;
    }
    return "Base URL phải dùng giao thức HTTPS (hoặc localhost khi chạy cục bộ).";
  } catch {
    return "Nhập URL HTTPS hợp lệ.";
  }
}

function base64Url(bytes: Uint8Array): string {
  let binary = "";
  bytes.forEach((byte) => {
    binary += String.fromCharCode(byte);
  });
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

export function createCodeVerifier(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return base64Url(bytes);
}

export async function createCodeChallenge(verifier: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier));
  return base64Url(new Uint8Array(digest));
}

export async function buildOpenRouterAuthUrl(origin: string, verifier: string): Promise<string> {
  const url = new URL("https://openrouter.ai/auth");
  url.searchParams.set("callback_url", `${origin}/system-admin?tab=ai`);
  url.searchParams.set("code_challenge", await createCodeChallenge(verifier));
  url.searchParams.set("code_challenge_method", "S256");
  return url.toString();
}

export function providerKind(preset: string): AiProviderKind {
  return PRESET_DEFAULTS[preset]?.kind ?? "openai_compatible";
}
