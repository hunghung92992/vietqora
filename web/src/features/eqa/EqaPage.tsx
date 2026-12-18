import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { BarChart3, ClipboardCheck, FileText, Layers3 } from "lucide-react";
import { useSearchParams } from "react-router-dom";

import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { useAuth } from "@/contexts/auth-context";
import { eqaApi } from "./api";
import { getEqaPermissions } from "./permissions";
import { ErrorBoundary } from "@/components/ui/error-boundary";
import { ProgramsRoundsTab } from "./components/ProgramsRoundsTab";
import { ResultsEvaluationTab } from "./components/ResultsEvaluationTab";
import { ReviewEvidenceTab } from "./components/ReviewEvidenceTab";
import type { EqaRound } from "./types";

const AnalyticsChartsTab = React.lazy(() =>
  import("./components/AnalyticsChartsTab").then((module) => ({ default: module.AnalyticsChartsTab })),
);

type TabId = "programs" | "results" | "analytics" | "documents";
const TABS: Array<{ id: TabId; label: string; icon: typeof Layers3 }> = [
  { id: "programs", label: "Chương trình & đợt", icon: Layers3 },
  { id: "results", label: "Nhập & đánh giá KQ", icon: ClipboardCheck },
  { id: "analytics", label: "Phân tích xu hướng", icon: BarChart3 },
  { id: "documents", label: "Hồ sơ ngoại kiểm", icon: FileText },
];

export function EqaPage() {
  const { me, isSuperAdmin } = useAuth();
  const permissions = getEqaPermissions(me);
  const [params, setParams] = useSearchParams();
  const requestedTab = params.get("tab");
  const tab: TabId = TABS.some((item) => item.id === requestedTab)
    ? (requestedTab as TabId)
    : "programs";
  const roundId = params.get("round") ?? "";
  const [tabRefs] = React.useState(() => new Map<TabId, HTMLButtonElement>());
  const round = useQuery({
    queryKey: ["eqa", "round", roundId],
    queryFn: () => eqaApi.getRound(roundId),
    enabled: Boolean(roundId) && Boolean(me) && !(isSuperAdmin && !me?.super_context),
  });

  if (isSuperAdmin && !me?.super_context) {
    return <Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Chọn một phòng xét nghiệm trước khi mở Ngoại kiểm EQA.</CardContent></Card>;
  }

  const selectTab = (next: TabId) => {
    const nextParams = new URLSearchParams(params);
    nextParams.set("tab", next);
    setParams(nextParams, { replace: true });
  };
  const handleTabKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const current = Math.max(0, TABS.findIndex((item) => item.id === tab));
    const index = event.key === "Home" ? 0 : event.key === "End" ? TABS.length - 1 : (current + (event.key === "ArrowRight" ? 1 : -1) + TABS.length) % TABS.length;
    const next = TABS[index].id;
    selectTab(next);
    tabRefs.get(next)?.focus();
  };

  return (
    <div className="mx-auto w-full max-w-[1600px] space-y-4 p-4 md:p-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div><p className="text-xs font-medium uppercase tracking-[0.16em] text-primary">Ngoại kiểm</p><h1 className="mt-1 text-2xl font-semibold tracking-tight">Chương trình và đánh giá EQA</h1><p className="mt-1 max-w-3xl text-sm text-muted-foreground">Theo dõi đợt mẫu, nhập kết quả đa mẫu và liên kết SKPH/CAPA theo quy trình ISO 13528.</p></div>
        <Badge variant={permissions.isViewer ? "secondary" : "outline"}>{permissions.isViewer ? "Chỉ xem" : "Đang vận hành"}</Badge>
      </div>
      <Card><CardContent className="p-2"><div className="grid grid-cols-2 gap-1 lg:grid-cols-4" role="tablist" aria-label="Các khu vực EQA" onKeyDown={handleTabKeyDown}>{TABS.map(({ id, label, icon: Icon }) => <button key={id} id={`eqa-tab-${id}`} ref={(node) => { if (node) tabRefs.set(id, node); else tabRefs.delete(id); }} type="button" role="tab" aria-controls={`eqa-panel-${id}`} aria-selected={tab === id} tabIndex={tab === id ? 0 : -1} onClick={() => selectTab(id)} className={`flex min-h-10 items-center justify-center gap-2 rounded-md px-3 text-sm transition-colors ${tab === id ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:bg-muted"}`}><Icon className="size-4" aria-hidden="true" />{label}</button>)}</div></CardContent></Card>
      {tab === "programs" ? <section id="eqa-panel-programs" role="tabpanel" aria-labelledby="eqa-tab-programs"><ProgramsRoundsTab permissions={permissions} /></section> : null}
      {tab === "results" ? <section id="eqa-panel-results" role="tabpanel" aria-labelledby="eqa-tab-results"><ResultsEvaluationTab roundId={roundId} round={(round.data as EqaRound | undefined) ?? null} roundLoading={round.isPending} roundError={round.error} permissions={permissions} /></section> : null}
      {tab === "analytics" ? <section id="eqa-panel-analytics" role="tabpanel" aria-labelledby="eqa-tab-analytics"><ErrorBoundary fallback={<Card><CardContent className="p-8 text-center text-sm text-destructive">Không thể tải biểu đồ EQA.</CardContent></Card>}><React.Suspense fallback={<Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Đang tải biểu đồ…</CardContent></Card>}><AnalyticsChartsTab roundId={roundId} /></React.Suspense></ErrorBoundary></section> : null}
      {tab === "documents" ? <section id="eqa-panel-documents" role="tabpanel" aria-labelledby="eqa-tab-documents"><ReviewEvidenceTab roundId={roundId} round={(round.data as EqaRound | undefined) ?? null} roundError={round.error} permissions={permissions} /></section> : null}
    </div>
  );
}
