import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { iso2429Api } from "./api";
import { PersonnelMatrixPanel } from "./PersonnelMatrixPanel";
import type { ChapterLiveLinks } from "./types";

interface ChapterSpecialPanelProps {
  tenantId: string;
  year: number;
  chapterNo: number;
  canViewPersonnel: boolean;
  canManagePersonnel: boolean;
  canEditChapter: boolean;
  chapterLinks: ChapterLiveLinks | undefined;
}

export function ChapterSpecialPanel({
  tenantId,
  year,
  chapterNo,
  canViewPersonnel,
  canManagePersonnel,
  canEditChapter,
  chapterLinks,
}: ChapterSpecialPanelProps) {
  const qc = useQueryClient();
  const [riskCode, setRiskCode] = React.useState("");
  const [riskDesc, setRiskDesc] = React.useState("");
  const [prob, setProb] = React.useState(2);
  const [sev, setSev] = React.useState(3);
  const [loc, setLoc] = React.useState("");
  const [temp, setTemp] = React.useState("22.0");
  const [hum, setHum] = React.useState("55.0");

  const personnelQ = useQuery({
    queryKey: ["iso2429", tenantId, "personnel-matrix", year],
    queryFn: () => iso2429Api.personnelMatrix(year),
    enabled: chapterNo === 3 && canViewPersonnel,
  });
  const referralsQ = useQuery({
    queryKey: ["iso2429", tenantId, "referrals"],
    queryFn: () => iso2429Api.listReferrals(),
    enabled: chapterNo === 4,
  });
  const surveysQ = useQuery({
    queryKey: ["iso2429", tenantId, "surveys", year],
    queryFn: () => iso2429Api.listSurveys(year),
    enabled: chapterNo === 4,
  });
  const regDocsQ = useQuery({
    queryKey: ["iso2429", tenantId, "reg-docs"],
    queryFn: () => iso2429Api.listRegulatory(),
    enabled: chapterNo === 7,
  });
  const risksQ = useQuery({
    queryKey: ["iso2429", tenantId, "risks", year],
    queryFn: () => iso2429Api.listRisks(year),
    enabled: chapterNo === 10,
  });
  const envQ = useQuery({
    queryKey: ["iso2429", tenantId, "env-logs", year],
    queryFn: () => iso2429Api.listEnvLogs(year),
    enabled: chapterNo === 12,
  });
  const safetyQ = useQuery({
    queryKey: ["iso2429", tenantId, "safety-checks", year],
    queryFn: () => iso2429Api.listSafetyChecks(year),
    enabled: chapterNo === 12,
  });

  const createPersonnelMut = useMutation({
    mutationFn: iso2429Api.createPersonnel,
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["iso2429", tenantId, "personnel-matrix"] }),
  });
  const createRiskMut = useMutation({
    mutationFn: iso2429Api.createRisk,
    onSuccess: () => {
      setRiskCode("");
      setRiskDesc("");
      void qc.invalidateQueries({ queryKey: ["iso2429", tenantId, "risks", year] });
    },
  });
  const createEnvMut = useMutation({
    mutationFn: iso2429Api.createEnvLog,
    onSuccess: () => {
      setLoc("");
      void qc.invalidateQueries({ queryKey: ["iso2429", tenantId, "env-logs", year] });
    },
  });

  if (chapterNo === 3) {
    return (
      <PersonnelMatrixPanel
        canView={canViewPersonnel}
        canManage={canManagePersonnel}
        data={personnelQ.data}
        isLoading={personnelQ.isLoading}
        busy={createPersonnelMut.isPending}
        onCreatePersonnel={(body) => createPersonnelMut.mutate(body)}
      />
    );
  }

  if (chapterNo === 4) {
    return (
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        <div className="rounded-md border border-border p-3 space-y-2">
          <div className="text-xs font-medium">Đợt khảo sát hài lòng năm {year}</div>
          {(surveysQ.data ?? []).length === 0 ? (
            <p className="text-xs text-muted-foreground">Chưa tạo đợt khảo sát nào cho năm {year}.</p>
          ) : (
            <ul className="space-y-1 text-xs">
              {(surveysQ.data ?? []).map((s) => (
                <li key={s.id} className="flex items-center justify-between rounded bg-muted/30 px-2.5 py-1.5">
                  <span>Khảo sát năm {s.fiscal_year}</span>
                  <Badge variant={s.status === "OPEN" ? "success" : "secondary"}>{s.status}</Badge>
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="rounded-md border border-border p-3 space-y-2">
          <div className="text-xs font-medium">Phòng xét nghiệm chuyển gửi mẫu</div>
          {(referralsQ.data ?? []).length === 0 ? (
            <p className="text-xs text-muted-foreground">Chưa khai báo đơn vị chuyển gửi.</p>
          ) : (
            <ul className="space-y-1 text-xs">
              {(referralsQ.data ?? []).map((r) => (
                <li key={r.id} className="flex items-center justify-between rounded bg-muted/30 px-2.5 py-1.5">
                  <span className="font-medium">{r.code} — {r.display_name}</span>
                  <Badge variant={r.is_active ? "success" : "secondary"}>
                    {r.is_active ? "Đang hợp tác" : "Ngừng"}
                  </Badge>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    );
  }

  if (chapterNo === 7) {
    return (
      <div className="space-y-2">
        <p className="text-xs text-muted-foreground">
          Giấy phép lưu hành &amp; CO/CQ hóa chất (đơn giá và giá trị tồn kho VNĐ luôn ẩn khỏi tủ 2429-BYT).
        </p>
        {(regDocsQ.data ?? []).length === 0 ? (
          <p className="rounded-md border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
            Chưa có giấy phép lưu hành / CO / CQ nào được gắn.
          </p>
        ) : (
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {(regDocsQ.data ?? []).map((doc) => (
              <div key={doc.id} className="flex items-center justify-between rounded-md border border-border p-2.5 text-xs">
                <div>
                  <div className="font-medium">{doc.doc_kind}</div>
                  <div className="text-[11px] text-muted-foreground">Hạn: {doc.expires_at ?? "Không thời hạn"}</div>
                </div>
                {doc.is_expiring_soon && <Badge variant="warning">Sắp hết hạn</Badge>}
              </div>
            ))}
          </div>
        )}
      </div>
    );
  }

  if (chapterNo === 10) {
    return (
      <div className="space-y-3">
        {canEditChapter && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (!riskCode.trim() || !riskDesc.trim()) return;
              createRiskMut.mutate({
                risk_code: riskCode.trim(),
                description: riskDesc.trim(),
                probability: prob,
                severity: sev,
                review_year: year,
              });
            }}
            className="grid grid-cols-1 gap-2 rounded-md border border-border bg-muted/20 p-3 sm:grid-cols-6"
          >
            <input value={riskCode} onChange={(e) => setRiskCode(e.target.value)} required placeholder="Mã rủi ro..." className="h-8 rounded-md border border-input bg-background px-2 text-xs" />
            <input value={riskDesc} onChange={(e) => setRiskDesc(e.target.value)} required placeholder="Mô tả rủi ro..." className="h-8 rounded-md border border-input bg-background px-2 text-xs sm:col-span-2" />
            <select aria-label="Xác suất" value={prob} onChange={(e) => setProb(Number(e.target.value))} className="h-8 rounded-md border border-input bg-background px-2 text-xs">
              {[1, 2, 3, 4, 5].map((n) => <option key={n} value={n}>XS: {n}</option>)}
            </select>
            <select aria-label="Mức độ" value={sev} onChange={(e) => setSev(Number(e.target.value))} className="h-8 rounded-md border border-input bg-background px-2 text-xs">
              {[1, 2, 3, 4, 5].map((n) => <option key={n} value={n}>MĐ: {n}</option>)}
            </select>
            <Button type="submit" size="sm" disabled={createRiskMut.isPending}>
              <Plus className="mr-1 size-3.5" aria-hidden="true" />
              Thêm rủi ro
            </Button>
          </form>
        )}
        <div className="space-y-1.5">
          {(risksQ.data ?? []).length === 0 ? (
            <p className="rounded-md border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
              Chưa ghi nhận mục nào trong Sổ Quản lý Rủi ro năm {year}.
            </p>
          ) : (
            (risksQ.data ?? []).map((r) => (
              <div key={r.id} className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border p-2.5 text-xs">
                <div>
                  <span className="font-mono font-medium">{r.risk_code}</span> — {r.description}
                </div>
                <div className="flex items-center gap-1.5">
                  <Badge variant={r.risk_score >= 12 ? "destructive" : "secondary"}>
                    Điểm {r.risk_score} ({r.probability}×{r.severity})
                  </Badge>
                  <Badge variant="outline">{r.status}</Badge>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    );
  }

  if (chapterNo === 12) {
    return (
      <div className="space-y-3">
        {canEditChapter && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (!loc.trim()) return;
              createEnvMut.mutate({
                fiscal_year: year,
                location_code: loc.trim(),
                measured_at: new Date().toISOString(),
                temperature_c: Number(temp),
                humidity_pct: Number(hum),
              });
            }}
            className="grid grid-cols-1 gap-2 rounded-md border border-border bg-muted/20 p-3 sm:grid-cols-4"
          >
            <input value={loc} onChange={(e) => setLoc(e.target.value)} required placeholder="Vị trí (VD: Tủ lạnh 2-8°C)..." className="h-8 rounded-md border border-input bg-background px-2 text-xs" />
            <input type="number" step="0.1" value={temp} onChange={(e) => setTemp(e.target.value)} aria-label="Nhiệt độ (°C)" placeholder="°C" className="h-8 rounded-md border border-input bg-background px-2 text-xs" />
            <input type="number" step="0.1" value={hum} onChange={(e) => setHum(e.target.value)} aria-label="Độ ẩm (%)" placeholder="% ẩm" className="h-8 rounded-md border border-input bg-background px-2 text-xs" />
            <Button type="submit" size="sm" disabled={createEnvMut.isPending}>Ghi nhiệt độ/ẩm</Button>
          </form>
        )}
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div className="rounded-md border border-border p-3 text-xs">
            <div className="mb-2 font-medium">Nhật ký Nhiệt độ – Độ ẩm ({(envQ.data ?? []).length})</div>
            {(envQ.data ?? []).slice(0, 6).map((e) => (
              <div key={e.id} className="flex justify-between border-t border-border/50 py-1 tabular-nums">
                <span>{e.location_code}</span>
                <span>{e.temperature_c ?? "—"}°C · {e.humidity_pct ?? "—"}%</span>
              </div>
            ))}
          </div>
          <div className="rounded-md border border-border p-3 text-xs">
            <div className="mb-2 font-medium">Kiểm tra thiết bị an toàn ({(safetyQ.data ?? []).length})</div>
            {(safetyQ.data ?? []).slice(0, 6).map((s) => (
              <div key={s.id} className="flex justify-between border-t border-border/50 py-1">
                <span>{s.equipment_type}</span>
                <Badge variant={s.outcome === "PASS" ? "success" : "warning"}>{s.outcome}</Badge>
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  const entries = Object.entries(chapterLinks?.sources ?? {});
  return (
    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
      {entries.length === 0 ? (
        <p className="text-xs text-muted-foreground">Chưa có liên kết dữ liệu tự động cho chương này.</p>
      ) : (
        entries.map(([key, count]) => (
          <div key={key} className="flex items-center justify-between rounded-md border border-border bg-card px-3 py-2 text-xs">
            <span className="text-muted-foreground">{key}</span>
            <span className="font-semibold tabular-nums text-foreground">{count}</span>
          </div>
        ))
      )}
    </div>
  );
}
