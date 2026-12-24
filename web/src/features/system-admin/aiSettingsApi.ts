import { apiRequest } from "@/lib/api";

export type AiMode = "SYSTEM_DEFAULT" | "DISABLED" | "LAB_API_KEY" | "OPENROUTER_OAUTH";
export type AiProviderKind = "gemini" | "openai_compatible";

export interface AiPreset {
  id: string;
  base_url: string;
  model: string;
  provider_kind: AiProviderKind;
  docs_url: string;
}

export interface AiSettings {
  mode: AiMode;
  provider_preset: string;
  provider_kind: AiProviderKind;
  base_url: string | null;
  model: string;
  api_key_hint: string | null;
  has_api_key: boolean;
  daily_quota: number;
  oauth_connected_at: string | null;
  last_tested_at: string | null;
  last_test_ok: boolean | null;
  system_ai_available: boolean;
  presets: AiPreset[];
}

export interface UpdateAiSettings {
  mode: AiMode;
  provider_preset: string;
  provider_kind: AiProviderKind;
  base_url: string | null;
  model: string;
  api_key?: string;
  clear_api_key: boolean;
  daily_quota: number;
}

export interface TestAiSettings {
  provider_kind?: AiProviderKind;
  base_url?: string | null;
  model?: string;
  api_key?: string;
}

export interface AiTestResult {
  ok: boolean;
  latency_ms: number;
  detail: string;
}

export interface DiscoveredAiModel {
  id: string;
  label: string;
}

export interface ListModelsRequest {
  provider_kind?: AiProviderKind;
  base_url?: string | null;
  api_key?: string;
}

export interface ListModelsReply {
  models: DiscoveredAiModel[];
  source: string;
}

export interface OAuthExchange {
  code: string;
  code_verifier: string;
  model?: string;
  daily_quota?: number;
}

export const aiSettingsApi = {
  get: () => apiRequest<AiSettings>("/assistant/settings"),
  update: (body: UpdateAiSettings) => apiRequest<AiSettings>("/assistant/settings", { method: "PUT", body }),
  test: (body: TestAiSettings = {}) => apiRequest<AiTestResult>("/assistant/settings/test", { method: "POST", body }),
  listModels: (body: ListModelsRequest = {}) =>
    apiRequest<ListModelsReply>("/assistant/settings/models", { method: "POST", body }),
  exchange: (body: OAuthExchange) =>
    apiRequest<AiSettings>("/assistant/settings/openrouter/exchange", { method: "POST", body }),
};
