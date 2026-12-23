import * as React from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { HIV_LOG_TYPE_LABELS, detectClientPii } from "./constants";
import type { HivLogType, HivSpecimenLogDto } from "./types";

interface HivSpecimenLogCardProps {
  logs: HivSpecimenLogDto[];
  canEdit: boolean;
  busy: boolean;
  onCreateLog: (payload: Record<string, unknown>) => Promise<unknown>;
}

export function HivSpecimenLogCard({ logs, canEdit, busy, onCreateLog }: HivSpecimenLogCardProps) {
  const [logType, setLogType] = React.useState<HivLogType>("IQC_CT");
  const [logCode, setLogCode] = React.useState("");
  const [logReagent, setLogReagent] = React.useState("");
  const [logSummary, setLogSummary] = React.useState("");
  const [err, setErr] = React.useState<string | null>(null);

  const handleCreateLog = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    if (!logCode.trim()) return;
    const pii = detectClientPii(logCode) ?? detectClientPii(logReagent) ?? detectClientPii(logSummary);
    if (pii) {
      setErr(pii);
      return;
    }
    await onCreateLog({
      log_type: logType,
      anonymous_code: logCode.trim(),
      reagent_or_unit: logReagent.trim(),
      result_summary: logSummary.trim(),
    });
    setLogCode("");
    setLogReagent("");
    setLogSummary("");
  };

  return (
    <Card>
      <CardHeader className="pb-2">
        <CardTitle className="text-base">Nhật ký Mẫu ẩn danh & Nội kiểm HIV (Vạch C/T)</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3">
        {err && <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-2.5 text-xs text-destructive">{err}</div>}
        {canEdit && (
          <form onSubmit={handleCreateLog} className="grid gap-2.5 rounded-xl border border-border bg-muted/20 p-3 md:grid-cols-5">
            <select
              aria-label="Loại nhật ký"
              value={logType}
              onChange={(e) => setLogType(e.target.value as HivLogType)}
              className="h-9 rounded-md border border-input bg-background px-2 text-xs"
            >
              {(Object.keys(HIV_LOG_TYPE_LABELS) as HivLogType[]).map((k) => (
                <option key={k} value={k}>{HIV_LOG_TYPE_LABELS[k]}</option>
              ))}
            </select>
            <Input placeholder="Mã mẫu / Phiên IQC ẩn danh" value={logCode} onChange={(e) => setLogCode(e.target.value)} />
            <Input placeholder="Sinh phẩm / Đơn vị gửi" value={logReagent} onChange={(e) => setLogReagent(e.target.value)} />
            <Input placeholder="KQ (VD: Chứng âm C+/T-, dương C+/T+ Đạt)" value={logSummary} onChange={(e) => setLogSummary(e.target.value)} />
            <Button type="submit" size="sm" disabled={busy || !logCode.trim()}>Ghi nhật ký</Button>
          </form>
        )}
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-border text-muted-foreground">
                <th className="py-2 pr-3">Ngày</th>
                <th className="py-2 pr-3">Loại sổ</th>
                <th className="py-2 pr-3">Mã ẩn danh</th>
                <th className="py-2 pr-3">Sinh phẩm / Đơn vị</th>
                <th className="py-2">Kết quả / Tóm tắt</th>
              </tr>
            </thead>
            <tbody>
              {logs.length === 0 ? (
                <tr><td colSpan={5} className="py-5 text-center text-muted-foreground">Chưa có bản ghi nhật ký mẫu / nội kiểm nào.</td></tr>
              ) : logs.map((l) => (
                <tr key={l.id} className="border-b border-border/60">
                  <td className="py-2 pr-3 whitespace-nowrap">{l.log_date}</td>
                  <td className="py-2 pr-3"><Badge variant="outline" className="text-[10px]">{HIV_LOG_TYPE_LABELS[l.log_type]}</Badge></td>
                  <td className="py-2 pr-3 font-mono font-medium">{l.anonymous_code}</td>
                  <td className="py-2 pr-3">{l.reagent_or_unit || "—"}</td>
                  <td className="py-2">{l.result_summary || l.note || "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}
