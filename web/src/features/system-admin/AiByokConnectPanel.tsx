import { ExternalLink, Loader2, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import type { DiscoveredAiModel } from "./aiSettingsApi";
import { PRESET_DEFAULTS } from "./aiSettingsUtils";

export interface AiByokConnectPanelProps {
  preset: string;
  savedPreset: string | null;
  baseUrl: string;
  model: string;
  apiKey: string;
  quota: string;
  hasSavedKey: boolean;
  savedKeyHint: string | null;
  clearKey: boolean;
  formError: string | null;
  disabled: boolean;
  discoveredModels: DiscoveredAiModel[];
  loadingModels: boolean;
  modelsStatus: string | null;
  onSelectPreset: (id: string) => void;
  onBaseUrlChange: (value: string) => void;
  onModelChange: (value: string) => void;
  onApiKeyChange: (value: string) => void;
  onClearKey: () => void;
  onQuotaChange: (value: string) => void;
  onDiscoverModels: () => void;
}

export function AiByokConnectPanel({
  preset, savedPreset, baseUrl, model, apiKey, quota, hasSavedKey, savedKeyHint, clearKey,
  formError, disabled, discoveredModels, loadingModels, modelsStatus,
  onSelectPreset, onBaseUrlChange, onModelChange, onApiKeyChange, onClearKey, onQuotaChange, onDiscoverModels,
}: AiByokConnectPanelProps) {
  const current = PRESET_DEFAULTS[preset] ?? PRESET_DEFAULTS.gemini;
  const samePresetSaved = hasSavedKey && savedPreset === preset && !clearKey;
  const canDiscover = !disabled && !loadingModels && (Boolean(apiKey.trim()) || samePresetSaved);
  const savedLabel = savedPreset ? (PRESET_DEFAULTS[savedPreset]?.label ?? savedPreset) : null;
  const listId = `ai-models-${preset}`;

  return (
    <div className="space-y-4 rounded-md border border-border bg-card p-4">
      <div className="space-y-2">
        <span className="block text-xs font-semibold text-foreground">
          Bước 1 · Chọn nhà cung cấp AI
        </span>
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {Object.entries(PRESET_DEFAULTS).map(([id, item]) => {
            const active = preset === id;
            return (
              <button
                key={id}
                type="button"
                disabled={disabled}
                aria-pressed={active}
                data-testid={`ai-preset-${id}`}
                onClick={() => onSelectPreset(id)}
                className={`flex min-h-14 flex-col items-start justify-between gap-1.5 rounded-md border p-3 text-left transition-colors ${
                  active
                    ? "border-primary bg-primary/5 ring-1 ring-primary/30"
                    : "border-border bg-background hover:bg-secondary/60"
                }`}
              >
                <div className="flex w-full items-center justify-between gap-1.5">
                  <span className="text-xs font-semibold text-foreground">{item.label}</span>
                  <Badge variant={id === "gemini" || id === "groq" ? "success" : "secondary"} className="text-[10px]">
                    {item.badge}
                  </Badge>
                </div>
                <span className="font-mono text-[11px] text-muted-foreground">
                  {item.model || "URL & Model tự cấu hình"}
                </span>
              </button>
            );
          })}
        </div>
      </div>

      <div className="space-y-2.5 rounded-md border border-primary/20 bg-primary/5 p-3 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-semibold text-foreground">
            Bước 2 · Kết nối nhanh {current.label} (2 bước — chỉ làm 1 lần)
          </span>
          {current.key_url ? (
            <Button asChild size="sm" variant="outline">
              <a href={current.key_url} target="_blank" rel="noopener noreferrer">
                <ExternalLink className="size-3.5" aria-hidden="true" />
                <span>{current.cta_label ?? `Mở trang lấy API key (${current.label})`}</span>
              </a>
            </Button>
          ) : null}
        </div>
        <ol className="list-decimal space-y-1 pl-4 text-muted-foreground">
          <li>{current.steps[0]}</li>
          <li>{current.steps[1]}</li>
        </ol>
      </div>

      <div className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label htmlFor="ai-key">API Key ({current.label})</Label>
          <Input
            id="ai-key"
            type="password"
            autoComplete="new-password"
            disabled={disabled}
            value={apiKey}
            onChange={(e) => onApiKeyChange(e.target.value)}
            placeholder={
              samePresetSaved
                ? "Đã lưu khóa — dán khóa mới để đổi"
                : `Dán API Key ${current.label} vào đây`
            }
          />
          {samePresetSaved ? (
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">
                Đã lưu ({current.label}): <strong className="font-mono">{savedKeyHint ?? "••••"}</strong>
              </span>
              <button
                type="button"
                className="text-destructive underline underline-offset-2"
                onClick={onClearKey}
              >
                Xóa key đã lưu
              </button>
            </div>
          ) : hasSavedKey && savedLabel && !clearKey ? (
            <p className="text-xs text-muted-foreground">
              Khóa hiện lưu thuộc <strong>{savedLabel}</strong> ({savedKeyHint ?? "••••"}). Dán khóa{" "}
              <strong>{current.label}</strong> mới để chuyển nhà cung cấp.
            </p>
          ) : null}
          {clearKey ? (
            <p className="text-xs text-warning">Khóa đã lưu sẽ bị xóa khi bấm Lưu cấu hình.</p>
          ) : null}
        </div>

        <div className="space-y-1.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <Label htmlFor="ai-model">Model AI</Label>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={!canDiscover}
              data-testid="ai-discover-models"
              onClick={onDiscoverModels}
              className="h-7 px-2.5 text-xs"
            >
              {loadingModels ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : (
                <RefreshCw className="size-3.5" aria-hidden="true" />
              )}
              <span>Tải danh sách model mới nhất</span>
            </Button>
          </div>

          {discoveredModels.length > 0 ? (
            <select
              aria-label="Chọn nhanh model mới nhất từ nhà cung cấp"
              data-testid="ai-discovered-select"
              disabled={disabled}
              value={discoveredModels.some((m) => m.id === model) ? model : ""}
              onChange={(e) => {
                if (e.target.value) onModelChange(e.target.value);
              }}
              className="flex h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-xs shadow-xs focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
            >
              <option value="">
                -- Chọn từ {discoveredModels.length} model trực tiếp ({current.label}) --
              </option>
              {discoveredModels.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </select>
          ) : null}

          <Input
            id="ai-model"
            list={current.models.length > 0 ? listId : undefined}
            disabled={disabled}
            value={model}
            onChange={(e) => onModelChange(e.target.value)}
            placeholder={current.model || "VD: llama3.1:8b"}
          />
          {current.models.length > 0 ? (
            <>
              <datalist id={listId}>
                {current.models.map((m) => (
                  <option key={m} value={m} />
                ))}
              </datalist>
              {discoveredModels.length === 0 ? (
                <div className="flex flex-wrap gap-1 pt-0.5">
                  {current.models.slice(0, 5).map((m) => (
                    <button
                      key={m}
                      type="button"
                      disabled={disabled}
                      onClick={() => onModelChange(m)}
                      className={`rounded border px-2 py-0.5 font-mono text-[11px] transition-colors ${
                        model === m
                          ? "border-primary bg-primary/10 text-primary"
                          : "border-border bg-background text-muted-foreground hover:bg-secondary"
                      }`}
                    >
                      {m}
                    </button>
                  ))}
                </div>
              ) : null}
            </>
          ) : null}
          {modelsStatus ? (
            <p className="text-[11px] text-muted-foreground" role="status">
              {modelsStatus}
            </p>
          ) : null}
        </div>
      </div>

      {preset === "custom_openai" ? (
        <div className="space-y-1.5">
          <Label htmlFor="ai-url">Base URL (HTTPS hoặc localhost nội bộ)</Label>
          <Input
            id="ai-url"
            type="url"
            disabled={disabled}
            value={baseUrl}
            placeholder="https://gateway.example/v1 hoặc http://localhost:11434/v1"
            onChange={(e) => onBaseUrlChange(e.target.value)}
          />
        </div>
      ) : null}

      <div className="space-y-1.5 sm:max-w-xs">
        <Label htmlFor="ai-quota">Lượt tối đa mỗi ngày</Label>
        <Input
          id="ai-quota"
          type="number"
          min={1}
          max={100000}
          disabled={disabled}
          value={quota}
          onChange={(e) => onQuotaChange(e.target.value)}
        />
      </div>

      {formError ? (
        <p role="alert" className="text-xs text-destructive">
          {formError}
        </p>
      ) : null}
    </div>
  );
}
