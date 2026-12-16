import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { Activity, Archive, Cable, Inbox, Radio } from "lucide-react";
import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { useAuth } from "@/contexts/auth-context";
import { lisBridgeApi } from "./api";
import { getLisBridgePermissions } from "./permissions";
import { AgentsTab } from "./components/AgentsTab";
import { ArchiveTab } from "./components/ArchiveTab";
import { MappingsTab } from "./components/MappingsTab";
import { QuarantineTab } from "./components/QuarantineTab";

type TabId = "agents" | "mappings" | "quarantine" | "archive";
const tabs: Array<{ id: TabId; label: string; icon: typeof Radio }> = [
  { id: "agents", label: "Trạm & Kênh", icon: Radio },
  { id: "mappings", label: "Ánh xạ", icon: Cable },
  { id: "quarantine", label: "Cách ly", icon: Inbox },
  { id: "archive", label: "Kho & Replay", icon: Archive },
];

export function LisBridgePage() {
  const { me } = useAuth();
  const permissions = getLisBridgePermissions(me);
  const [tab, setTab] = React.useState<TabId>("agents");
  const stats = useQuery({ queryKey: ["lis-bridge", "stats"], queryFn: lisBridgeApi.stats, refetchInterval: 30_000 });
  const activeStats = stats.data;
  const handleTabKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const index = tabs.findIndex(({ id }) => id === tab);
    const nextIndex = event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : (index + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length;
    setTab(tabs[nextIndex].id);
  };
  return <main className="mx-auto w-full max-w-[1600px] space-y-4 p-4 md:p-6"><div className="flex flex-wrap items-start justify-between gap-3"><div><p className="text-xs font-medium uppercase tracking-[0.16em] text-primary">Vận hành LIS</p><h1 className="mt-1 text-2xl font-semibold tracking-tight">Cầu nối thiết bị & đồng bộ ngoại tuyến</h1><p className="mt-1 max-w-3xl text-sm text-muted-foreground">Giám sát trạm Edge, ánh xạ mã máy, hàng đợi cách ly và cứu hộ Replay theo chính sách Zero-PII.</p></div><Badge variant="outline">{permissions.role === "VIEWER" ? "Chỉ xem" : permissions.role === "LAB_STAFF" ? "Vận hành" : "Quản trị"}</Badge></div><div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4"><Kpi icon={Radio} label="Trạm trực tuyến" value={`${activeStats?.agents_online ?? "—"}/${activeStats?.agents_total ?? "—"}`} /><Kpi icon={Activity} label="Điểm IQC hôm nay" value={activeStats?.points_staged_today ?? "—"} /><Kpi icon={Inbox} label="Đang cách ly" value={activeStats?.quarantine_pending ?? "—"} /><Kpi icon={Archive} label="Replay" value="Capture-first" /></div><Card><CardContent className="p-2"><div className="grid grid-cols-2 gap-1 md:grid-cols-4" role="tablist" aria-label="Các khu vực cầu nối LIS" onKeyDown={handleTabKeyDown}>{tabs.map(({ id, label, icon: Icon }) => <button key={id} id={`lis-tab-${id}`} type="button" role="tab" aria-selected={tab === id} aria-controls={`lis-panel-${id}`} tabIndex={tab === id ? 0 : -1} onClick={() => setTab(id)} className={`flex min-h-10 items-center justify-center gap-2 rounded-md px-3 text-sm transition-colors ${tab === id ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:bg-muted"}`}><Icon className="size-4" aria-hidden="true" />{label}{id === "quarantine" && activeStats?.quarantine_pending ? <span className="rounded-full bg-amber-400 px-1.5 text-[10px] text-amber-950">{activeStats.quarantine_pending}</span> : null}</button>)}</div></CardContent></Card>{tab === "agents" && <section id="lis-panel-agents" role="tabpanel" aria-labelledby="lis-tab-agents"><AgentsTab canAdminister={permissions.canAdminister} canOperate={permissions.canOperate} /></section>}{tab === "mappings" && <section id="lis-panel-mappings" role="tabpanel" aria-labelledby="lis-tab-mappings"><MappingsTab canEdit={permissions.canEditMappings} /></section>}{tab === "quarantine" && <section id="lis-panel-quarantine" role="tabpanel" aria-labelledby="lis-tab-quarantine"><QuarantineTab canProcess={permissions.canProcessQuarantine} /></section>}{tab === "archive" && <section id="lis-panel-archive" role="tabpanel" aria-labelledby="lis-tab-archive"><ArchiveTab permissions={permissions} /></section>}</main>;
}
function Kpi({ icon: Icon, label, value }: { icon: typeof Radio; label: string; value: string | number }) { return <Card><CardContent className="flex items-center gap-3 p-3"><span className="rounded-md bg-primary/10 p-2 text-primary"><Icon className="size-4" aria-hidden="true" /></span><div><p className="text-[11px] text-muted-foreground">{label}</p><p className="font-mono text-lg font-semibold tabular-nums">{value}</p></div></CardContent></Card>; }
