import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, CheckCircle2, ExternalLink, KeyRound, Loader2, Save, Settings2, Sparkles, Zap } from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError } from "@/lib/api";
import { aiSettingsApi, type AiMode } from "./aiSettingsApi";
import {
  MODE_LABELS, OPENROUTER_MODEL_OPTIONS, PRESET_DEFAULTS, buildOpenRouterAuthUrl,
  createCodeVerifier, providerKind, validateBaseUrl, validateModel, validateQuota,
} from "./aiSettingsUtils";

const MODES: AiMode[] = ["SYSTEM_DEFAULT", "DISABLED", "LAB_API_KEY", "OPENROUTER_OAUTH"];
const VERIFIER_KEY = "vietqora_ai_pkce_verifier";

export function AiSettingsTab() {
  const { me } = useAuth();
  const tenantId = me?.tenant.id ?? "";
  const client = useQueryClient();
  const query = useQuery({
    queryKey: ["lab-ai-settings", tenantId],
    queryFn: aiSettingsApi.get,
    enabled: Boolean(tenantId),
  });
  const data = query.data;

  const [mode, setMode] = React.useState<AiMode>("SYSTEM_DEFAULT");
  const [preset, setPreset] = React.useState("gemini");
  const [baseUrl, setBaseUrl] = React.useState("");
  const [model, setModel] = React.useState("gemini-2.5-flash");
  const [quota, setQuota] = React.useState("100");
  const [key, setKey] = React.useState("");
  const [clearKey, setClearKey] = React.useState(false);
  const [message, setMessage] = React.useState("");
  const [failure, setFailure] = React.useState("");

  React.useEffect(() => {
    if (!data) return;
    setMode(data.mode);
    setPreset(data.provider_preset);
    setBaseUrl(data.base_url ?? PRESET_DEFAULTS[data.provider_preset]?.base_url ?? "");
    setModel(data.model);
    setQuota(String(data.daily_quota));
  }, [data]);

  const save = useMutation({
    mutationFn: () => {
      const isOauth = mode === "OPENROUTER_OAUTH";
      const activeKeyMode = mode === "LAB_API_KEY" || isOauth;
      const safeQuota = Number.isFinite(Number(quota)) && Number(quota) >= 1 && Number(quota) <= 100000 ? Number(quota) : 100;
      const effPreset = isOauth ? "openrouter" : preset;
      const safeModel = isOauth
        ? (model.includes("/") ? model.trim() : PRESET_DEFAULTS.openrouter.model)
        : (model.trim() || PRESET_DEFAULTS[preset]?.model || "gemini-2.5-flash");
      return aiSettingsApi.update({
        mode,
        provider_preset: effPreset,
        provider_kind: providerKind(effPreset),
        base_url: isOauth ? PRESET_DEFAULTS.openrouter.base_url : activeKeyMode ? baseUrl.trim() || null : null,
        model: activeKeyMode && !isOauth ? model.trim() : safeModel,
        api_key: key.trim() || undefined,
        clear_api_key: clearKey,
        daily_quota: safeQuota,
      });
    },
    onSuccess: async (saved) => {
      client.setQueryData(["lab-ai-settings", tenantId], saved);
      await client.invalidateQueries({ queryKey: ["assistant-status"] });
      setKey("");
      setClearKey(false);
      setFailure("");
      setMessage("Đã lưu cấu hình Trợ lý AI của phòng xét nghiệm.");
    },
    onError: (err: unknown) =>
      setFailure(err instanceof ApiError ? err.detail : "Không lưu được cấu hình AI."),
  });

  const test = useMutation({
    mutationFn: () =>
      aiSettingsApi.test(
        mode === "LAB_API_KEY" && key.trim()
          ? { provider_kind: providerKind(preset), base_url: baseUrl.trim() || null, model: model.trim(), api_key: key.trim() }
          : {},
      ),
    onSuccess: (result) => {
      void client.invalidateQueries({ queryKey: ["lab-ai-settings", tenantId] });
      setMessage(`${result.detail} (${result.latency_ms} ms)`);
      setFailure(result.ok ? "" : result.detail);
    },
    onError: (err: unknown) =>
      setFailure(err instanceof ApiError ? err.detail : "Không kiểm tra được kết nối AI."),
  });

  React.useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const code = params.get("code");
    if (!code) return;
    const verifier = window.sessionStorage.getItem(VERIFIER_KEY);
    window.history.replaceState({}, "", `${window.location.pathname}?tab=ai`);
    if (!verifier) {
      setFailure("Thiếu phiên xác thực PKCE tạm thời. Vui lòng bấm đăng nhập lại.");
      return;
    }
    window.sessionStorage.removeItem(VERIFIER_KEY);
    void aiSettingsApi
      .exchange({ code, code_verifier: verifier, model: model.includes("/") ? model.trim() : undefined, daily_quota: Number(quota) || 100 })
      .then(async (saved) => {
        client.setQueryData(["lab-ai-settings", tenantId], saved);
        await client.invalidateQueries({ queryKey: ["assistant-status"] });
        setMode(saved.mode);
        setFailure("");
        setMessage("Đã kết nối tài khoản OpenRouter thành công.");
      })
      .catch((err: unknown) =>
        setFailure(err instanceof ApiError ? err.detail : "Không đổi được mã đăng nhập OpenRouter."),
      )
      .finally(() => window.sessionStorage.removeItem(VERIFIER_KEY));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const startOAuth = async () => {
    try {
      const verifier = createCodeVerifier();
      window.sessionStorage.setItem(VERIFIER_KEY, verifier);
      window.location.assign(await buildOpenRouterAuthUrl(window.location.origin, verifier));
    } catch {
      window.sessionStorage.removeItem(VERIFIER_KEY);
      setFailure("Trình duyệt không hỗ trợ tạo phiên xác thực PKCE an toàn.");
    }
  };

  const defaults = PRESET_DEFAULTS[preset] ?? PRESET_DEFAULTS.gemini;
  const needsKey = mode === "LAB_API_KEY" && (!data?.has_api_key || clearKey) && !key.trim();
  const formError =
    mode === "LAB_API_KEY"
      ? (validateModel(model) ??
        (preset === "custom_openai" || baseUrl.trim() ? validateBaseUrl(baseUrl) : null) ??
        validateQuota(Number(quota)) ??
        (needsKey ? "Vui lòng nhập API Key cho chế độ Dùng API Key riêng." : null))
      : null;

  return (
    <section className="space-y-4 pb-20" aria-label="Cấu hình Trợ lý AI">
      <header className="flex flex-wrap items-start justify-between gap-3 border-b border-border pb-3">
        <div className="flex items-start gap-3">
          <div className="rounded-md bg-primary/10 p-2 text-primary">
            <Sparkles className="size-5" aria-hidden="true" />
          </div>
          <div>
            <h2 className="text-base font-semibold">Cấu hình Trợ lý AI cho phòng xét nghiệm</h2>
            <p className="mt-1 text-xs text-muted-foreground">
              Cấu hình riêng cho từng Lab. Khóa API được mã hóa AES-256-GCM trên máy chủ và không bao giờ hiển thị lại nguyên văn.
            </p>
          </div>
        </div>
        {data?.last_tested_at ? (
          <Badge variant={data.last_test_ok ? "success" : "destructive"}>
            {data.last_test_ok ? "Kết nối AI hợp lệ" : "Lần kiểm tra gần nhất lỗi"}
          </Badge>
        ) : null}
      </header>

      {failure ? <Alert variant="destructive" role="alert"><AlertCircle aria-hidden="true" /><AlertDescription>{failure}</AlertDescription></Alert> : null}
      {message && !failure ? <Alert variant="success" role="status"><CheckCircle2 aria-hidden="true" /><AlertDescription>{message}</AlertDescription></Alert> : null}

      <fieldset className="grid gap-2 sm:grid-cols-2" disabled={save.isPending || test.isPending}>
        <legend className="mb-2 text-xs font-semibold">Chế độ hoạt động</legend>
        {MODES.map((item) => (
          <label
            key={item}
            className={`flex min-h-12 cursor-pointer items-start gap-2 rounded-md border p-3 text-xs ${
              mode === item ? "border-primary bg-primary/5" : "border-border bg-card"
            }`}
          >
            <input type="radio" name="ai-mode" value={item} checked={mode === item} className="mt-0.5 accent-primary" onChange={() => {
              setMode(item);
              if (item === "OPENROUTER_OAUTH") {
                setPreset("openrouter");
                setBaseUrl(PRESET_DEFAULTS.openrouter.base_url);
                if (!model.includes("/")) setModel(PRESET_DEFAULTS.openrouter.model);
              }
            }} />
            <span>
              <strong>{MODE_LABELS[item]}</strong>
              {item === "SYSTEM_DEFAULT" ? (
                <span className="mt-1 block text-muted-foreground">
                  {data?.system_ai_available ? "Máy chủ đã bật AI mặc định." : "Dùng AI hệ thống nếu máy chủ có cấu hình."}
                </span>
              ) : null}
            </span>
          </label>
        ))}
      </fieldset>

      {mode === "LAB_API_KEY" ? (
        <div className="space-y-4 rounded-md border border-border bg-card p-4">
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="ai-provider">Nhà cung cấp</Label>
              <Select
                id="ai-provider"
                value={preset}
                onChange={(e) => {
                  const next = e.target.value;
                  setPreset(next);
                  const d = PRESET_DEFAULTS[next];
                  if (d) { setBaseUrl(d.base_url); setModel(d.model); }
                }}
              >
                {Object.entries(PRESET_DEFAULTS).map(([id, item]) => (
                  <option key={id} value={id}>{item.label}</option>
                ))}
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="ai-model">Model</Label>
              <Input id="ai-model" value={model} maxLength={128} onChange={(e) => setModel(e.target.value)} />
            </div>
          </div>

          {preset === "custom_openai" || (baseUrl && baseUrl !== defaults.base_url) ? (
            <div className="space-y-1.5">
              <Label htmlFor="ai-url">Base URL (HTTPS hoặc localhost nội bộ)</Label>
              <Input id="ai-url" type="url" value={baseUrl} placeholder="https://gateway.example/v1" onChange={(e) => setBaseUrl(e.target.value)} />
            </div>
          ) : null}

          {defaults.key_url ? (
            <a className="inline-flex min-h-9 items-center gap-1.5 text-xs font-medium text-primary underline-offset-4 hover:underline" href={defaults.key_url} target="_blank" rel="noreferrer">
              <ExternalLink className="size-3.5" aria-hidden="true" /> Mở trang lấy API key ({defaults.label})
            </a>
          ) : null}

          <div className="space-y-1.5">
            <Label htmlFor="ai-key">API Key riêng</Label>
            <Input
              id="ai-key"
              type="password"
              autoComplete="new-password"
              value={key}
              onChange={(e) => { setKey(e.target.value); if (e.target.value.trim()) setClearKey(false); }}
              placeholder={data?.has_api_key ? "Đã lưu khóa — nhập khóa mới để thay" : "Nhập API key"}
            />
            {data?.has_api_key && !clearKey ? (
              <div className="flex items-center justify-between text-xs">
                <span className="text-muted-foreground">Đã lưu: <strong className="font-mono">{data.api_key_hint ?? "••••"}</strong></span>
                <button type="button" className="text-destructive underline underline-offset-2" onClick={() => setClearKey(true)}>Xóa key đã lưu</button>
              </div>
            ) : null}
            {clearKey ? <p className="text-xs text-warning">Khóa đã lưu sẽ bị xóa khi bấm Lưu cấu hình.</p> : null}
          </div>

          <div className="space-y-1.5 sm:max-w-xs">
            <Label htmlFor="ai-quota">Lượt tối đa mỗi ngày</Label>
            <Input id="ai-quota" type="number" min={1} max={100000} value={quota} onChange={(e) => setQuota(e.target.value)} />
          </div>
          {formError ? <p role="alert" className="text-xs text-destructive">{formError}</p> : null}
        </div>
      ) : null}

      {mode === "OPENROUTER_OAUTH" ? (
        <div className="space-y-3 rounded-md border border-border bg-card p-4">
          <p className="text-xs text-muted-foreground">
            Đăng nhập 1-chạm bằng tài khoản OpenRouter (hỗ trợ Google/Email) để dùng Gemini, GPT, Claude, DeepSeek… Nếu chưa nạp số dư, chọn <strong className="font-mono">openrouter/free</strong>.
          </p>
          {data?.oauth_connected_at && data.has_api_key ? (
            <p className="text-xs text-foreground">
              Đã kết nối OpenRouter (<span className="font-mono">{data.api_key_hint ?? "••••"}</span>).
            </p>
          ) : null}
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="ai-or-model">Model OpenRouter (dạng vendor/model)</Label>
              <Input id="ai-or-model" list="openrouter-models" value={model} onChange={(e) => setModel(e.target.value)} placeholder="google/gemini-2.5-flash" />
              <datalist id="openrouter-models">
                {OPENROUTER_MODEL_OPTIONS.map((m) => <option key={m.id} value={m.id}>{m.label}</option>)}
              </datalist>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="ai-or-quota">Lượt tối đa mỗi ngày</Label>
              <Input id="ai-or-quota" type="number" min={1} max={100000} value={quota} onChange={(e) => setQuota(e.target.value)} />
            </div>
          </div>
          <Button type="button" onClick={() => void startOAuth()}>
            <KeyRound className="size-4" aria-hidden="true" /> Đăng nhập bằng tài khoản OpenRouter (1-chạm)
          </Button>
        </div>
      ) : null}

      <footer className="flex flex-wrap items-center justify-start gap-2 border-t border-border pt-3">
        <Button type="button" variant="outline" disabled={test.isPending || query.isPending || mode === "DISABLED"} onClick={() => test.mutate()}>
          {test.isPending ? <Loader2 className="size-4 animate-spin" aria-hidden="true" /> : <Zap className="size-4" aria-hidden="true" />} Kiểm tra kết nối
        </Button>
        <Button type="button" disabled={save.isPending || query.isPending || Boolean(formError)} onClick={() => save.mutate()}>
          {save.isPending ? <Loader2 className="size-4 animate-spin" aria-hidden="true" /> : <Save className="size-4" aria-hidden="true" />} Lưu cấu hình
        </Button>
      </footer>

      {query.isPending ? <p role="status" className="text-xs text-muted-foreground"><Loader2 className="mr-2 inline size-3.5 animate-spin" aria-hidden="true" />Đang tải cấu hình…</p> : null}
      <p className="flex items-start gap-2 text-[11px] text-muted-foreground">
        <Settings2 className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" /> Chỉ Quản trị Lab mới thay đổi được cấu hình này. Hạn mức áp dụng riêng cho từng Lab.
      </p>
    </section>
  );
}
