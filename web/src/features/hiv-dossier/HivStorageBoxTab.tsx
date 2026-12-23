import * as React from "react";
import { Plus, Snowflake } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { STORAGE_BOX_PRESETS, clampBoxDimension, detectClientPii, upsertStorageSlot } from "./constants";
import { HivSpecimenLogCard } from "./HivSpecimenLogCard";
import type { HivSpecimenLogDto, HivStorageBoxDto, HivStorageSlot } from "./types";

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
  const [sizePreset, setSizePreset] = React.useState<string>("7x10");
  const [rowsInput, setRowsInput] = React.useState("7");
  const [colsInput, setColsInput] = React.useState("10");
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

  const resolvedRows = clampBoxDimension(Number.parseInt(rowsInput, 10), 7);
  const resolvedCols = clampBoxDimension(Number.parseInt(colsInput, 10), 10);

  const handleSelectPreset = (key: string) => {
    setSizePreset(key);
    const found = STORAGE_BOX_PRESETS.find((p) => p.key === key);
    if (found) {
      setRowsInput(String(found.rows));
      setColsInput(String(found.cols));
    }
  };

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
    setErr(null);
    if (!freezerCode.trim() || !boxCode.trim()) return;
    await onCreateBox({
      freezer_code: freezerCode.trim(),
      rack_code: rackCode.trim(),
      box_code: boxCode.trim(),
      temperature_c: -20,
      rows_count: resolvedRows,
      cols_count: resolvedCols,
      slots_json: [],
    });
    setBoxCode("");
    setShowNewBox(false);
  };

  const totalSlots = currentBox ? currentBox.rows_count * currentBox.cols_count : 0;

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-3">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Snowflake className="size-4 text-primary" />{" "}
              {currentBox
                ? `Sơ đồ Hộp lưu mẫu -20°C (HIVBM005 · ${currentBox.rows_count}×${currentBox.cols_count} = ${totalSlots} vị trí)`
                : "Sơ đồ Hộp lưu mẫu -20°C (HIVBM005 · Tùy chọn kích thước hộp)"}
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
            <form onSubmit={handleCreateBox} className="space-y-2.5 rounded-xl border border-border bg-muted/20 p-3">
              <div className="grid gap-2.5 sm:grid-cols-4">
                <Input placeholder="Mã tủ lạnh (VD: TU-AM20-01)" value={freezerCode} onChange={(e) => setFreezerCode(e.target.value)} />
                <Input placeholder="Ngăn / Giá" value={rackCode} onChange={(e) => setRackCode(e.target.value)} />
                <Input placeholder="Số hộp (VD: HOP-2026-01)" value={boxCode} onChange={(e) => setBoxCode(e.target.value)} />
                <select
                  aria-label="Kích thước hộp lưu mẫu"
                  value={sizePreset}
                  onChange={(e) => handleSelectPreset(e.target.value)}
                  className="h-9 rounded-md border border-input bg-background px-2.5 text-xs"
                >
                  {STORAGE_BOX_PRESETS.map((p) => (
                    <option key={p.key} value={p.key}>{p.label}</option>
                  ))}
                  <option value="custom">Tùy chỉnh (1–12 hàng × 1–12 cột)</option>
                </select>
              </div>
              <div className="flex flex-wrap items-center justify-between gap-2">
                {sizePreset === "custom" ? (
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    <Label htmlFor="hiv-box-rows">Hàng (1–12)</Label>
                    <Input id="hiv-box-rows" type="number" min={1} max={12} value={rowsInput} onChange={(e) => setRowsInput(e.target.value)} className="h-8 w-20" />
                    <Label htmlFor="hiv-box-cols">Cột (1–12)</Label>
                    <Input id="hiv-box-cols" type="number" min={1} max={12} value={colsInput} onChange={(e) => setColsInput(e.target.value)} className="h-8 w-20" />
                  </div>
                ) : (
                  <span className="text-xs text-muted-foreground">Mỗi hộp trong cùng phòng có thể chọn kích thước khác nhau (1×1 đến 12×12).</span>
                )}
                <Button type="submit" size="sm" disabled={busy || !boxCode.trim()}>
                  Tạo hộp {resolvedRows}×{resolvedCols} ({resolvedRows * resolvedCols} ô)
                </Button>
              </div>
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
                  {b.box_code} ({b.rows_count}×{b.cols_count}) · {b.freezer_code} ({b.temperature_c}°C) · {(b.slots_json ?? []).length}/{b.rows_count * b.cols_count}
                </button>
              ))}
            </div>
          )}

          {currentBox ? (
            <div className="space-y-3">
              <div className="overflow-x-auto">
                <div
                  className="grid gap-1.5"
                  style={{
                    gridTemplateColumns: `repeat(${currentBox.cols_count}, minmax(60px, 1fr))`,
                    minWidth: `${Math.max(320, currentBox.cols_count * 64)}px`,
                  }}
                >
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

      <HivSpecimenLogCard logs={logs} canEdit={canEdit} busy={busy} onCreateLog={onCreateLog} />
    </div>
  );
}
