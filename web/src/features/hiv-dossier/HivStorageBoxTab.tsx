import * as React from "react";
import { Plus, Snowflake } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { HIV_LOG_TYPE_LABELS, detectClientPii, upsertStorageSlot } from "./constants";
import type { HivLogType, HivSpecimenLogDto, HivStorageBoxDto, HivStorageSlot } from "./types";

interface HivStorageBoxTabProps {
  boxes: HivStorageBoxDto[];
  logs: HivSpecimenLogDto[];
  canEdit: boolean;
  busy: boolean;
  onCreateBox: (payload: Record<string, unknown>) => Promise<unknown>;
  onUpdateBoxSlots: (id: string, slots: HivStorageSlot[]) => Promise<unknown>;
  onCreateLog: (payload: Record<string, unknown>) => Promise<unknown>;
}

export function HivStorageBoxTab({
  boxes,
  logs,
  canEdit,
  busy,
  onCreateBox,
  onUpdateBoxSlots,
  onCreateLog,
}: HivStorageBoxTabProps) {
  const [selectedBoxId, setSelectedBoxId] = React.useState<string>("");
  const [activeSlot, setActiveSlot] = React.useState<number | null>(null);
  const [slotCode, setSlotCode] = React.useState("");
  const [slotStatus, setSlotStatus] = React.useState<"POS" | "IND" | "NEG" | "EQA">("POS");
  const [showNewBox, setShowNewBox] = React.useState(false);
  const [freezerCode, setFreezerCode] = React.useState("TU-AM20-01");
  const [rackCode, setRackCode] = React.useState("NGAN-1");
  const [boxCode, setBoxCode] = React.useState("");
  const [logType, setLogType] = React.useState<HivLogType>("IQC_CT");
  const [logCode, setLogCode] = React.useState("");
  const [logReagent, setLogReagent] = React.useState("");
  const [logSummary, setLogSummary] = React.useState("");
  const [err, setErr] = React.useState<string | null>(null);

  const currentBox = React.useMemo(
    () => boxes.find((b) => b.id === selectedBoxId) ?? boxes[0] ?? null,
    [boxes, selectedBoxId],
  );

  const slotMap = React.useMemo(() => {
    const map = new Map<number, HivStorageSlot>();
    for (const s of currentBox?.slots_json ?? []) map.set(s.slot, s);
    return map;
  }, [currentBox]);

  const handleOpenSlot = (n: number) => {
    const existing = slotMap.get(n);
    setActiveSlot(n);
    setSlotCode(existing?.code ?? "");
    setSlotStatus(existing?.status ?? "POS");
    setErr(null);
  };

  const handleSaveSlot = async (clear = false) => {
    if (!currentBox || activeSlot === null) return;
    setErr(null);
    if (!clear) {
      const pii = detectClientPii(slotCode);
      if (pii) {
        setErr(pii);
        return;
      }
    }
    const nextSlots = upsertStorageSlot(
      currentBox.slots_json ?? [],
      clear ? null : { slot: activeSlot, code: slotCode.trim(), status: slotStatus, date: new Date().toISOString().slice(0, 10) },
      activeSlot,
    );
    await onUpdateBoxSlots(currentBox.id, nextSlots);
    setActiveSlot(null);
  };

  const handleCreateBox = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!freezerCode.trim() || !boxCode.trim()) return;
    await onCreateBox({
      freezer_code: freezerCode.trim(),
      rack_code: rackCode.trim(),
      box_code: boxCode.trim(),
      temperature_c: -20,
      rows_count: 7,
      cols_count: 10,
      slots_json: [],
    });
    setBoxCode("");
    setShowNewBox(false);
  };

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

  const totalSlots = currentBox ? currentBox.rows_count * currentBox.cols_count : 70;

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-3">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Snowflake className="size-4 text-primary" /> Sơ đồ Hộp lưu mẫu -20°C (HIVBM005 · 7×10 = 70 vị trí · Zero-PII)
            </CardTitle>
            <p className="text-xs text-muted-foreground">
              Chỉ nhập Mã số mẫu PXN ẩn danh (VD: HIV-26-001) — không nhập họ tên, năm sinh, CCCD hay SĐT người bệnh.
            </p>
          </div>
          {canEdit && (
            <Button size="sm" onClick={() => setShowNewBox((s) => !s)}>
              <Plus className="size-3.5" /> Thêm hộp -20°C
            </Button>
          )}
        </CardHeader>
        <CardContent className="space-y-3">
          {err && <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-2.5 text-xs text-destructive">{err}</div>}
          {showNewBox && canEdit && (
            <form onSubmit={handleCreateBox} className="grid gap-2.5 rounded-xl border border-border bg-muted/20 p-3 sm:grid-cols-4">
              <Input placeholder="Mã tủ lạnh (VD: TU-AM20-01)" value={freezerCode} onChange={(e) => setFreezerCode(e.target.value)} />
              <Input placeholder="Ngăn / Giá" value={rackCode} onChange={(e) => setRackCode(e.target.value)} />
              <Input placeholder="Số hộp (VD: HOP-2026-01)" value={boxCode} onChange={(e) => setBoxCode(e.target.value)} />
              <Button type="submit" size="sm" disabled={busy}>Tạo hộp 7×10</Button>
            </form>
          )}

          {boxes.length > 0 && (
            <div className="flex flex-wrap gap-2">
              {boxes.map((b) => (
                <button
                  key={b.id}
                  type="button"
                  onClick={() => { setSelectedBoxId(b.id); setActiveSlot(null); }}
                  className={`rounded-lg border px-3 py-1.5 text-xs font-medium ${
                    currentBox?.id === b.id ? "border-primary bg-primary/10 text-primary" : "border-border bg-card text-foreground"
                  }`}
                >
                  {b.box_code} · {b.freezer_code} ({b.temperature_c}°C) · {(b.slots_json ?? []).length}/{b.rows_count * b.cols_count}
                </button>
              ))}
            </div>
          )}

          {currentBox ? (
            <div className="space-y-3">
              <div className="overflow-x-auto">
                <div className="grid min-w-[640px] grid-cols-10 gap-1.5">
                  {Array.from({ length: totalSlots }, (_, idx) => {
                    const n = idx + 1;
                    const s = slotMap.get(n);
                    const tone = s?.status === "POS"
                      ? "border-rose-300 bg-rose-50 text-rose-900"
                      : s?.status === "IND"
                        ? "border-amber-300 bg-amber-50 text-amber-900"
                        : s
                          ? "border-sky-300 bg-sky-50 text-sky-900"
                          : "border-border bg-card text-muted-foreground hover:border-primary/50";
                    return (
                      <button
                        key={n}
                        type="button"
                        onClick={() => handleOpenSlot(n)}
                        className={`flex min-h-[46px] flex-col items-start justify-between rounded-md border p-1.5 text-left text-[10px] ${tone}`}
                      >
                        <span className="font-semibold">{n}</span>
                        <span className="w-full truncate font-mono">{s ? s.code : "Trống"}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              {activeSlot !== null && (
                <div className="flex flex-wrap items-end gap-2 rounded-xl border border-primary/40 bg-primary/5 p-3">
                  <div className="space-y-1">
                    <Label htmlFor="hiv-slot-code">Vị trí #{activeSlot} — Mã mẫu PXN ẩn danh</Label>
                    <Input id="hiv-slot-code" disabled={!canEdit} placeholder="VD: HIV-26-001" value={slotCode} onChange={(e) => setSlotCode(e.target.value)} className="h-8 w-44" />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="hiv-slot-st">Phân loại</Label>
                    <select id="hiv-slot-st" disabled={!canEdit} value={slotStatus} onChange={(e) => setSlotStatus(e.target.value as "POS" | "IND" | "NEG" | "EQA")} className="h-8 rounded-md border border-input bg-background px-2 text-xs">
                      <option value="POS">Dương tính (DT)</option>
                      <option value="IND">Không xác định (KXĐ)</option>
                      <option value="NEG">Âm tính đối chứng</option>
                      <option value="EQA">Mẫu EQA / IQC</option>
                    </select>
                  </div>
                  {canEdit && (
                    <>
                      <Button size="sm" disabled={busy || !slotCode.trim()} onClick={() => void handleSaveSlot(false)}>Lưu ô #{activeSlot}</Button>
                      {slotMap.has(activeSlot) && (
                        <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleSaveSlot(true)}>Xóa ô</Button>
                      )}
                    </>
                  )}
                  <Button size="sm" variant="ghost" onClick={() => setActiveSlot(null)}>Đóng</Button>
                </div>
              )}
            </div>
          ) : (
            <p className="py-4 text-center text-sm text-muted-foreground">Chưa có hộp lưu mẫu -20°C nào.</p>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">Nhật ký Mẫu ẩn danh & Nội kiểm HIV (Vạch C/T · Zero-PII)</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          {canEdit && (
            <form onSubmit={handleCreateLog} className="grid gap-2.5 rounded-xl border border-border bg-muted/20 p-3 md:grid-cols-5">
              <select value={logType} onChange={(e) => setLogType(e.target.value as HivLogType)} className="h-9 rounded-md border border-input bg-background px-2 text-xs">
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
    </div>
  );
}
