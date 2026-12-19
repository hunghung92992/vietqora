import * as React from "react";
import { CalendarDays, ClipboardCheck, Settings2, ShieldAlert } from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { useAuth } from "@/contexts/auth-context";
import { getCalendarPermissions } from "./permissions";
import { AlertsCenterTab } from "./AlertsCenterTab";
import { ScheduleHandoverTab } from "./ScheduleHandoverTab";
import { AnnualPlanTab } from "./AnnualPlanTab";
import { AlertSettingsTab } from "./AlertSettingsTab";

const TABS = [
  { id: "alerts", label: "Cảnh báo", icon: ShieldAlert },
  { id: "schedule", label: "Lịch & bàn giao", icon: CalendarDays },
  { id: "plans", label: "Kế hoạch 12 tháng", icon: ClipboardCheck },
  { id: "settings", label: "Cấu hình", icon: Settings2 },
] as const;
type TabId = (typeof TABS)[number]["id"];

export function CalendarPage() {
  const { me } = useAuth();
  const permissions = getCalendarPermissions(me);
  const enabled = Boolean(me?.tenant.enabled_modules.includes("MOD-015"));
  const [tab, setTab] = React.useState<TabId>("alerts");
  const visibleTabs = TABS.filter((item) => item.id !== "settings" || permissions.canConfigure);
  const selectTab = (id: TabId) => { if (id !== "settings" || permissions.canConfigure) setTab(id); };
  React.useEffect(() => { if (tab === "settings" && !permissions.canConfigure) setTab("alerts"); }, [permissions.canConfigure, tab]);
  if (!enabled) {
    return <Alert variant="destructive"><AlertDescription>Phân hệ lịch và cảnh báo chưa được bật cho phòng xét nghiệm này.</AlertDescription></Alert>;
  }
  return <div className="space-y-4">
    <header className="flex flex-col gap-1 border-b border-border pb-4"><p className="text-xs font-semibold text-primary">Vận hành phòng xét nghiệm</p><h1 className="text-xl font-semibold tracking-tight text-foreground">Lịch công việc & Trung tâm cảnh báo</h1><p className="max-w-2xl text-sm text-muted-foreground">Một nơi để theo dõi tín hiệu bất thường, bàn giao ca và kế hoạch chất lượng theo năm.</p></header>
    <div role="tablist" aria-label="Các khu vực lịch và cảnh báo" className="flex gap-1 overflow-x-auto border-b border-border">
      {visibleTabs.map(({ id, label, icon: Icon }) => <button key={id} type="button" role="tab" aria-selected={tab === id} aria-controls={`calendar-panel-${id}`} onClick={() => selectTab(id)} onKeyDown={(event) => { if (event.key === "ArrowRight") selectTab(visibleTabs[(visibleTabs.findIndex((item) => item.id === tab) + 1) % visibleTabs.length].id); if (event.key === "ArrowLeft") selectTab(visibleTabs[(visibleTabs.findIndex((item) => item.id === tab) - 1 + visibleTabs.length) % visibleTabs.length].id); }} className={`inline-flex min-h-11 shrink-0 items-center gap-2 border-b-2 px-3 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${tab === id ? "border-primary text-primary" : "border-transparent text-muted-foreground hover:border-border hover:text-foreground"}`}><Icon className="size-4" aria-hidden="true" />{label}</button>)}
    </div>
    <div id={`calendar-panel-${tab}`} role="tabpanel" tabIndex={0}>
      {tab === "alerts" ? <AlertsCenterTab permissions={permissions} /> : null}
      {tab === "schedule" ? <ScheduleHandoverTab permissions={permissions} /> : null}
      {tab === "plans" ? <AnnualPlanTab permissions={permissions} /> : null}
      {tab === "settings" ? <AlertSettingsTab permissions={permissions} /> : null}
    </div>
  </div>;
}

export default CalendarPage;
