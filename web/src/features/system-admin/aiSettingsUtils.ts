import type { AiMode, AiProviderKind } from "./aiSettingsApi";

export const PRESET_DEFAULTS: Record<
  string,
  { label: string; base_url: string; model: string; kind: AiProviderKind; key_url?: string }
> = {
  gemini: {
    label: "Google Gemini",
    base_url: "https://generativelanguage.googleapis.com/v1beta",
    model: "gemini-2.5-flash",
    kind: "gemini",
    key_url: "https://aistudio.google.com/app/apikey",
  },
  openai: {
    label: "OpenAI",
    base_url: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
    kind: "openai_compatible",
    key_url: "https://platform.openai.com/api-keys",
  },
  openrouter: {
    label: "OpenRouter",
    base_url: "https://openrouter.ai/api/v1",
    model: "google/gemini-2.5-flash",
    kind: "openai_compatible",
    key_url: "https://openrouter.ai/keys",
  },
  deepseek: {
    label: "DeepSeek",
    base_url: "https://api.deepseek.com/v1",
    model: "deepseek-chat",
    kind: "openai_compatible",
    key_url: "https://platform.deepseek.com/api_keys",
  },
  groq: {
    label: "Groq",
    base_url: "https://api.groq.com/openai/v1",
    model: "llama-3.3-70b-versatile",
    kind: "openai_compatible",
    key_url: "https://console.groq.com/keys",
  },
  custom_openai: {
    label: "Tự cấu hình OpenAI-compatible (Ollama / vLLM / LiteLLM)",
    base_url: "",
    model: "",
    kind: "openai_compatible",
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
  LAB_API_KEY: "Dùng API Key riêng",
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
