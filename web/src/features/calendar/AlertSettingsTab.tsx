import * as React from "react";
import { Save } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { calendarApi } from "./api";
import type { AlertSettings, CalendarPermissions } from "./types";
import { minutesToTime, parseJsonArrayText, timeToMinutes } from "./utils";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (value: boolean) => void }) {
  return (
    <label className="flex min-h-11 cursor-pointer items-center justify-between gap-3 rounded-md border border-border px-3">
      <span className="text-sm font-medium">{label}</span>
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} className="size-4 accent-primary" />
    </label>
  );
}

export function AlertSettingsTab({ permissions: _permissions }: { permissions: CalendarPermissions }) {
  const client = useQueryClient();
  const settings = useQuery({ queryKey: ["mod015", "settings"], queryFn: calendarApi.getSettings });
  const [form, setForm] = React.useState<AlertSettings | null>(null);
  const [delegationsOpen, setDelegationsOpen] = React.useState(false);
  const [delegationsText, setDelegationsText] = React.useState("[]");

  const parsedDelegations = React.useMemo(() => parseJsonArrayText(delegationsText), [delegationsText]);

  React.useEffect(() => {
    if (settings.data) setForm(settings.data);
  }, [settings.data]);

  const save = useMutation({
    mutationFn: () => {
      if (!form) throw new Error("Thiếu cấu hình.");
      const { tenant_id: _tenantId, ...body } = form;
      return calendarApi.updateSettings(body);
    },
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "settings"] }),
  });

  const error = settings.error ?? save.error;
  if (!form && settings.isPending) return <p className="text-sm text-muted-foreground">Đang tải cấu hình kênh cảnh báo…</p>;
  if (!form) return <Alert variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert>;

  const openDelegations = () => {
    setDelegationsText(JSON.stringify(form.delegations_json ?? [], null, 2));
    setDelegationsOpen(true);
  };

  const applyDelegations = () => {
    if (!parsedDelegations.value) return;
    setForm({ ...form, delegations_json: parsedDelegations.value });
    setDelegationsOpen(false);
  };

  return (
    <div className="space-y-4">
      {error ? <Alert variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert> : null}

      <Card>
        <CardHeader className="flex-row items-center justify-between">
          <div>
            <CardTitle>Kênh gửi cảnh báo</CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">
              Chỉ lưu endpoint/chat ID vận hành. Không nhập mật khẩu, token hoặc khóa bí mật.
            </p>
          </div>
          <Button onClick={() => save.mutate()} disabled={save.isPending}>
            <Save className="size-3.5" aria-hidden="true" /> Lưu cấu hình
          </Button>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-2">
          <Channel
            label="Email"
            enabled={form.email_enabled}
            endpoint={form.email_endpoint ?? ""}
            onToggle={(value) => setForm({ ...form, email_enabled: value })}
            onEndpoint={(value) => setForm({ ...form, email_endpoint: value })}
          />
          <Channel
            label="Zalo OA"
            enabled={form.zalo_oa_enabled}
            endpoint={form.zalo_oa_endpoint ?? ""}
            onToggle={(value) => setForm({ ...form, zalo_oa_enabled: value })}
            onEndpoint={(value) => setForm({ ...form, zalo_oa_endpoint: value })}
          />
          <Channel
            label="Telegram"
            enabled={form.telegram_enabled}
            endpoint={form.telegram_chat_id ?? ""}
            onToggle={(value) => setForm({ ...form, telegram_enabled: value })}
            onEndpoint={(value) => setForm({ ...form, telegram_chat_id: value })}
          />
          <div className="rounded-md border border-dashed border-border p-3 text-xs text-muted-foreground">
            Kênh chỉ được sử dụng khi bật và khi ngoài Giờ im lặng.
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader><CardTitle>Giờ im lặng & Bản tin sáng</CardTitle></CardHeader>
        <CardContent className="grid gap-4 sm:grid-cols-3">
          <TimeField label="Bắt đầu" value={form.quiet_hours_start_min} onChange={(value) => setForm({ ...form, quiet_hours_start_min: value })} />
          <TimeField label="Kết thúc" value={form.quiet_hours_end_min} onChange={(value) => setForm({ ...form, quiet_hours_end_min: value })} />
          <div className="space-y-2">
            <label className="text-xs font-medium" htmlFor="digest-time">Bản tin lúc</label>
            <Input
              id="digest-time"
              type="time"
              value={minutesToTime(form.daily_digest_time_min)}
              onChange={(e) => setForm({ ...form, daily_digest_time_min: timeToMinutes(e.target.value) })}
            />
            <label className="flex min-h-9 items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={form.daily_digest_enabled}
                onChange={(e) => setForm({ ...form, daily_digest_enabled: e.target.checked })}
              />
              Gửi bản tin hằng ngày
            </label>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex-row items-center justify-between">
          <div>
            <CardTitle>Ủy quyền nghỉ phép</CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">Danh sách JSON không chứa PII; dùng mã người dùng nội bộ nếu cần.</p>
          </div>
          <Button variant="outline" size="sm" onClick={openDelegations}>Chỉnh danh sách</Button>
        </CardHeader>
        <CardContent>
          <pre className="max-h-40 overflow-auto rounded-md bg-muted/50 p-3 text-xs">
            {JSON.stringify(form.delegations_json ?? [], null, 2)}
          </pre>
        </CardContent>
      </Card>

      <RightDrawer
        open={delegationsOpen}
        onClose={() => setDelegationsOpen(false)}
        title="Ủy quyền nghỉ phép"
        description="Mỗi mục gồm from_user_id, to_user_id, start_date và end_date."
        footer={
          <>
            <Button variant="outline" onClick={() => setDelegationsOpen(false)}>Hủy</Button>
            <Button onClick={applyDelegations} disabled={Boolean(parsedDelegations.error)}>
              Áp dụng vào bản nháp
            </Button>
          </>
        }
      >
        <div className="space-y-2">
          <textarea
            aria-label="Danh sách ủy quyền nghỉ phép JSON"
            className="min-h-56 w-full rounded-md border border-input bg-card px-3 py-2 font-mono text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            value={delegationsText}
            onChange={(e) => setDelegationsText(e.target.value)}
          />
          {parsedDelegations.error ? (
            <p className="text-xs text-destructive" role="alert">{parsedDelegations.error}</p>
          ) : null}
        </div>
      </RightDrawer>
    </div>
  );
}

function Channel({
  label,
  enabled,
  endpoint,
  onToggle,
  onEndpoint,
}: {
  label: string;
  enabled: boolean;
  endpoint: string;
  onToggle: (value: boolean) => void;
  onEndpoint: (value: string) => void;
}) {
  return (
    <div className="space-y-3 rounded-lg border border-border p-3">
      <Toggle label={`Bật ${label}`} checked={enabled} onChange={onToggle} />
      <label className="block space-y-1.5 text-xs font-medium">
        Endpoint / Chat ID
        <Input value={endpoint} onChange={(e) => onEndpoint(e.target.value)} />
      </label>
    </div>
  );
}

function TimeField({ label, value, onChange }: { label: string; value: number; onChange: (value: number) => void }) {
  return (
    <div className="space-y-2">
      <label className="text-xs font-medium">{label}</label>
      <Input type="time" value={minutesToTime(value)} onChange={(e) => onChange(timeToMinutes(e.target.value))} />
      <p className="text-[11px] text-muted-foreground">Múi giờ Việt Nam</p>
    </div>
  );
}
