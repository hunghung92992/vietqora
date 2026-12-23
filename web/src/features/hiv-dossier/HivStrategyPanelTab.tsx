import * as React from "react";
import { Plus, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { STRATEGY3_RULES, detectClientPii } from "./constants";
import type { HivStrategyPanelDto } from "./types";

interface HivStrategyPanelTabProps {
  panels: HivStrategyPanelDto[];
  canEdit: boolean;
  busy: boolean;
  onCreate: (payload: Record<string, unknown>) => Promise<unknown>;
  onToggleStatus: (id: string, nextStatus: "ACTIVE" | "RETIRED") => Promise<unknown>;
}

export function HivStrategyPanelTab({
  panels,
  canEdit,
  busy,
  onCreate,
  onToggleStatus,
}: HivStrategyPanelTabProps) {
  const [showForm, setShowForm] = React.useState(false);
  const [panelCode, setPanelCode] = React.useState("");
  const [effectiveFrom, setEffectiveFrom] = React.useState(new Date().toISOString().slice(0, 10));
  const [sp1Name, setSp1Name] = React.useState("Determine HIV-1/2");
  const [sp1Principle, setSp1Principle] = React.useState("Sắc ký miễn dịch (độ nhạy cao)");
  const [sp2Name, setSp2Name] = React.useState("SD Bioline HIV-1/2 3.0");
  const [sp2Principle, setSp2Principle] = React.useState("Miễn dịch nhanh kháng nguyên tái tổ hợp");
  const [sp3Name, setSp3Name] = React.useState("Vikía HIV 1/2");
  const [sp3Principle, setSp3Principle] = React.useState("Miễn dịch nhanh nguyên lý khác SP1/SP2");
  const [note, setNote] = React.useState("Áp dụng QĐ 2674/QĐ-BYT; lưu hồ sơ tối thiểu 5 năm.");
  const [err, setErr] = React.useState<string | null>(null);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    if (!panelCode.trim() || !sp1Name.trim() || !sp2Name.trim() || !sp3Name.trim()) {
      setErr("Vui lòng nhập mã phác đồ và đủ tên 3 sinh phẩm SP1, SP2, SP3.");
      return;
    }
    const pii = detectClientPii(panelCode) ?? detectClientPii(note);
    if (pii) {
      setErr(pii);
      return;
    }
    await onCreate({
      panel_code: panelCode.trim(),
      effective_from: effectiveFrom,
      sp1_name: sp1Name.trim(),
      sp1_principle: sp1Principle.trim(),
      sp2_name: sp2Name.trim(),
      sp2_principle: sp2Principle.trim(),
      sp3_name: sp3Name.trim(),
      sp3_principle: sp3Principle.trim(),
      algorithm_note: note.trim(),
    });
    setPanelCode("");
    setShowForm(false);
  };

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldCheck className="size-4 text-primary" />
            Lưu đồ Phiên giải Kết quả Khẳng định HIV — Chiến lược III (QĐ 2674/QĐ-BYT)
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div className="grid gap-2.5 md:grid-cols-2">
            {STRATEGY3_RULES.map((r) => (
              <div key={r.pattern} className="rounded-xl border border-border bg-muted/30 p-3">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-xs font-semibold text-foreground">{r.pattern}</span>
                  <Badge variant={r.result.includes("Dương") ? "destructive" : r.result.includes("Âm") ? "success" : "warning"}>
                    {r.result}
                  </Badge>
                </div>
                <p className="mt-1.5 text-xs text-muted-foreground">{r.action}</p>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-3">
          <div>
            <CardTitle className="text-base">Danh mục Bộ 3 Sinh phẩm (SP1 + SP2 + SP3) theo thời kỳ</CardTitle>
            <p className="text-xs text-muted-foreground">
              Ba sinh phẩm phải khác nguyên lý phản ứng hoặc khác kháng nguyên chuẩn bị theo quy định Bộ Y tế.
            </p>
          </div>
          {canEdit && (
            <Button size="sm" onClick={() => setShowForm((s) => !s)}>
              <Plus className="size-3.5" /> {showForm ? "Đóng biểu mẫu" : "Thêm phác đồ CL III"}
            </Button>
          )}
        </CardHeader>
        <CardContent className="space-y-4">
          {showForm && canEdit && (
            <form onSubmit={handleSubmit} className="space-y-3 rounded-xl border border-border bg-muted/20 p-3.5">
              {err && <div className="text-xs text-destructive">{err}</div>}
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="space-y-1">
                  <Label htmlFor="hiv-panel-code">Mã phác đồ</Label>
                  <Input id="hiv-panel-code" placeholder="VD: CL3-2026-Q1" value={panelCode} onChange={(e) => setPanelCode(e.target.value)} />
                </div>
                <div className="space-y-1">
                  <Label htmlFor="hiv-panel-date">Ngày áp dụng</Label>
                  <Input id="hiv-panel-date" type="date" value={effectiveFrom} onChange={(e) => setEffectiveFrom(e.target.value)} />
                </div>
              </div>
              <div className="grid gap-3 md:grid-cols-3">
                <div className="space-y-1">
                  <Label>SP1 (Sàng lọc độ nhạy cao)</Label>
                  <Input value={sp1Name} onChange={(e) => setSp1Name(e.target.value)} placeholder="Tên SP1" />
                  <Input value={sp1Principle} onChange={(e) => setSp1Principle(e.target.value)} placeholder="Nguyên lý SP1" />
                </div>
                <div className="space-y-1">
                  <Label>SP2 (Khẳng định 1)</Label>
                  <Input value={sp2Name} onChange={(e) => setSp2Name(e.target.value)} placeholder="Tên SP2" />
                  <Input value={sp2Principle} onChange={(e) => setSp2Principle(e.target.value)} placeholder="Nguyên lý SP2" />
                </div>
                <div className="space-y-1">
                  <Label>SP3 (Khẳng định 2)</Label>
                  <Input value={sp3Name} onChange={(e) => setSp3Name(e.target.value)} placeholder="Tên SP3" />
                  <Input value={sp3Principle} onChange={(e) => setSp3Principle(e.target.value)} placeholder="Nguyên lý SP3" />
                </div>
              </div>
              <div className="space-y-1">
                <Label htmlFor="hiv-panel-note">Ghi chú áp dụng</Label>
                <Input id="hiv-panel-note" value={note} onChange={(e) => setNote(e.target.value)} />
              </div>
              <div className="flex justify-end">
                <Button type="submit" size="sm" disabled={busy}>
                  Lưu phác đồ Chiến lược III
                </Button>
              </div>
            </form>
          )}

          {panels.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted-foreground">
              Chưa có phác đồ bộ 3 sinh phẩm nào. Quản trị Lab có thể khai báo phác đồ SP1–SP2–SP3 đang áp dụng.
            </p>
          ) : (
            <div className="space-y-3">
              {panels.map((p) => (
                <div key={p.id} className="rounded-xl border border-border p-3.5 space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-sm font-semibold">{p.panel_code}</span>
                      <Badge variant={p.status === "ACTIVE" ? "success" : "secondary"}>
                        {p.status === "ACTIVE" ? "Đang áp dụng" : "Đã thay thế"}
                      </Badge>
                      <span className="text-xs text-muted-foreground">Từ {p.effective_from}</span>
                    </div>
                    {canEdit && (
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={busy}
                        onClick={() => void onToggleStatus(p.id, p.status === "ACTIVE" ? "RETIRED" : "ACTIVE")}
                      >
                        {p.status === "ACTIVE" ? "Đánh dấu thay thế" : "Kích hoạt lại"}
                      </Button>
                    )}
                  </div>
                  <div className="grid gap-2 text-xs md:grid-cols-3">
                    <div className="rounded-lg bg-muted/40 p-2"><strong>SP1:</strong> {p.sp1_name}<div className="text-muted-foreground">{p.sp1_principle}</div></div>
                    <div className="rounded-lg bg-muted/40 p-2"><strong>SP2:</strong> {p.sp2_name}<div className="text-muted-foreground">{p.sp2_principle}</div></div>
                    <div className="rounded-lg bg-muted/40 p-2"><strong>SP3:</strong> {p.sp3_name}<div className="text-muted-foreground">{p.sp3_principle}</div></div>
                  </div>
                  {p.algorithm_note && <p className="text-xs text-muted-foreground">{p.algorithm_note}</p>}
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
