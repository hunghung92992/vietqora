import { useCallback, useEffect, useMemo, useState } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { apiClient } from "@/lib/api";
import type { IqcFilterChainDto, IqcHistoryResponse, IqcOperationalChainDto, IqcRunSource, IqcRunStatus, IqcSharedFilters } from "@/lib/types";
import { IQC_STATUS_META, shiftIsoDate, vietnamNowTimeHm, vietnamTodayIso } from "./constants";
import { IqcHistory } from "./IqcHistory";
import { IqcStaging } from "./IqcStaging";
import { IqcWorklist } from "./IqcWorklist";
import { StepTargetDrawer } from "./StepTargetDrawer";

export interface IqcSharedSelection {
  chainId?: string;
  equipmentId?: string;
  testId?: string;
  methodName?: string | null;
  lotId?: string;
  levelNo?: 1 | 2 | 3;
  dataType?: IqcOperationalChainDto["data_type"];
  runDate?: string;
}

interface IqcEntryTabProps {
  isViewer: boolean;
  canWrite: boolean;
  canManageIqc: boolean;
  hasCapaModule: boolean;
  onOpenCharts: (selection: IqcSharedSelection) => void;
}

const sources = [
  ["MANUAL", "Nhập tay"],
  ["EXCEL", "File / Dán Excel"],
  ["LIS_AUTO", "Tự động từ LIS"],
  ["ANALYZER_AUTO", "Tự động từ Máy XN"],
] as const;

const EMPTY_CHAINS: IqcOperationalChainDto[] = [];
const EMPTY_FILTERS: IqcFilterChainDto[] = [];

function options<T>(values: T[], id: (item: T) => string, title: (item: T) => string) {
  return Array.from(new Map(values.map((item) => [id(item), title(item)])))
    .sort(([, a], [, b]) => a.localeCompare(b, "vi", { numeric: true }));
}

export function IqcEntryTab({ isViewer, canWrite, canManageIqc, hasCapaModule, onOpenCharts }: IqcEntryTabProps) {
  const canEnter = canWrite && !isViewer;
  const [view, setView] = useState<"entry" | "history">("entry");
  const historyMode = !canEnter || view === "history";
  const [source, setSource] = useState<IqcRunSource>("MANUAL");
  const [historySource, setHistorySource] = useState<IqcRunSource | "">("");
  const [historyStatus, setHistoryStatus] = useState<IqcRunStatus | "">("");
  const [today, setToday] = useState(vietnamTodayIso);
  const [runDate, setRunDate] = useState(vietnamTodayIso);
  const [from, setFrom] = useState(() => shiftIsoDate(vietnamTodayIso(), -29));
  const [to, setTo] = useState(vietnamTodayIso);
  const [time, setTime] = useState("");
  const [acrossLevel, setAcrossLevel] = useState(true);
  const [filters, setFilters] = useState<IqcSharedFilters>({});
  const [busy, setBusy] = useState(false);
  const [stepTarget, setStepTarget] = useState<IqcOperationalChainDto | null>(null);
  const automatic = source === "LIS_AUTO" || source === "ANALYZER_AUTO";
  const chainDate = automatic ? today : runDate;

  useEffect(() => {
    const syncDay = () => {
      const next = vietnamTodayIso();
      if (next === today) return;
      setToday(next);
      setRunDate((day) => day === today ? next : day);
      setTo((day) => day === today ? next : day);
    };
    const timer = window.setInterval(syncDay, 30_000);
    document.addEventListener("visibilitychange", syncDay);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", syncDay);
    };
  }, [today]);

  const chains = useQuery({
    queryKey: ["mod003-iqc", "active-chains", chainDate, today],
    queryFn: () => apiClient.listActiveIqcChains({ on: chainDate }),
    enabled: !historyMode && Boolean(chainDate),
  });
  const rangeValid = Boolean(from && to && from <= to);
  const history = useInfiniteQuery({
    queryKey: ["mod003-iqc", "history", from, to, historySource, historyStatus, filters],
    queryFn: ({ pageParam }) => apiClient.getIqcHistory({
      from, to, ...filters, ...pageParam,
      source: historySource || undefined, status: historyStatus || undefined,
    }),
    enabled: historyMode && rangeValid,
    initialPageParam: null as IqcHistoryResponse["next_cursor"],
    getNextPageParam: (page) => page.next_cursor,
    placeholderData: (previousData) => previousData,
  });

  const allChains = chains.data?.items ?? EMPTY_CHAINS;
  const filterChains = useMemo(
    () => (historyMode ? history.data?.pages[0].filter_chains ?? EMPTY_FILTERS : allChains),
    [historyMode, history.data, allChains],
  );
  const equipmentOptions = options(filterChains, (item) => item.equipment_id, (item) => item.equipment_name);
  const onEquipment = filterChains.filter((item) => !filters.equipment_id || item.equipment_id === filters.equipment_id);
  const testOptions = options(onEquipment, (item) => item.test_id, (item) => `${item.test_code} · ${item.test_name}`);
  const lotOptions = options(onEquipment.filter((item) => !filters.test_id || item.test_id === filters.test_id),
    (item) => item.qc_lot_id, (item) => item.lot_number);

  const validFilters = useCallback((next: IqcSharedFilters): IqcSharedFilters => {
    const equipment = next.equipment_id && filterChains.some((item) => item.equipment_id === next.equipment_id)
      ? next.equipment_id : undefined;
    const matchesEquipment = filterChains.filter((item) => !equipment || item.equipment_id === equipment);
    const test = next.test_id && matchesEquipment.some((item) => item.test_id === next.test_id) ? next.test_id : undefined;
    const lot = next.qc_lot_id && matchesEquipment.some((item) =>
      (!test || item.test_id === test) && item.qc_lot_id === next.qc_lot_id) ? next.qc_lot_id : undefined;
    return { equipment_id: equipment, test_id: test, qc_lot_id: lot };
  }, [filterChains]);

  const filterDataReady = historyMode ? (history.isSuccess && !history.isPlaceholderData) : chains.isSuccess;
  useEffect(() => {
    if (!filterDataReady) return;
    const next = validFilters(filters);
    if (next.equipment_id !== filters.equipment_id || next.test_id !== filters.test_id || next.qc_lot_id !== filters.qc_lot_id) {
      setFilters(next);
    }
  }, [filterDataReady, validFilters, filters]);

  const machineChains = useMemo(() => allChains.filter((chain) => chain.equipment_id === filters.equipment_id),
    [allChains, filters.equipment_id]);
  const scopedChains = useMemo(() => machineChains.filter((chain) =>
    (!filters.test_id || chain.test_id === filters.test_id) && (!filters.qc_lot_id || chain.qc_lot_id === filters.qc_lot_id)),
    [machineChains, filters.test_id, filters.qc_lot_id]);

  return (
    <div className="min-w-0 space-y-3">
      {canEnter && (
        <div className="flex flex-wrap gap-1 border-b pb-2" role="group" aria-label="Nghiệp vụ nội kiểm">
          <Button type="button" size="sm" variant={!historyMode ? "default" : "ghost"} aria-pressed={!historyMode}
            disabled={busy} onClick={() => setView("entry")}>Nhập liệu</Button>
          <Button type="button" size="sm" variant={historyMode ? "default" : "ghost"} aria-pressed={historyMode}
            disabled={busy} onClick={() => setView("history")}>Lịch sử nhập</Button>
        </div>
      )}
      {!canEnter && <h2 className="text-sm font-semibold">Lịch sử nhập</h2>}
      <search aria-label="Bộ lọc nội kiểm IQC">
        <fieldset className="grid min-w-0 gap-2 rounded-md border bg-card p-3 sm:grid-cols-2 xl:grid-cols-3" disabled={busy}>
          <legend className="sr-only">Bộ lọc máy xét nghiệm, xét nghiệm và lô QC</legend>
          <label className="grid min-w-0 gap-1 text-xs">Máy xét nghiệm
            <Select value={filters.equipment_id ?? ""} className="text-base sm:text-sm"
              onChange={(event) => setFilters(validFilters({ ...filters, equipment_id: event.target.value || undefined }))}>
              <option value="">{historyMode ? "Tất cả máy" : "Chọn máy xét nghiệm"}</option>
              {equipmentOptions.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
            </Select>
          </label>
          <label className="grid min-w-0 gap-1 text-xs">Xét nghiệm
            <Select value={filters.test_id ?? ""} className="text-base sm:text-sm"
              onChange={(event) => setFilters(validFilters({ ...filters, test_id: event.target.value || undefined }))}>
              <option value="">Tất cả xét nghiệm ({testOptions.length})</option>
              {testOptions.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
            </Select>
          </label>
          <label className="grid min-w-0 gap-1 text-xs">Lô QC
            <Select value={filters.qc_lot_id ?? ""} className="text-base sm:text-sm"
              onChange={(event) => setFilters(validFilters({ ...filters, qc_lot_id: event.target.value || undefined }))}>
              <option value="">Tất cả lô QC ({lotOptions.length})</option>
              {lotOptions.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
            </Select>
          </label>
          {historyMode ? (
            <>
              <div className="grid grid-cols-2 gap-2">
                <label className="grid min-w-0 gap-1 text-xs">Từ ngày
                  <Input type="date" value={from} max={to || today} className="min-w-0 text-base tabular-nums sm:text-sm" onChange={(event) => setFrom(event.target.value)} />
                </label>
                <label className="grid min-w-0 gap-1 text-xs">Đến ngày
                  <Input type="date" value={to} min={from} max={today} className="min-w-0 text-base tabular-nums sm:text-sm" onChange={(event) => setTo(event.target.value)} />
                </label>
              </div>
              <label className="grid min-w-0 gap-1 text-xs">Nguồn nhập
                <Select value={historySource} className="text-base sm:text-sm" onChange={(event) => setHistorySource(event.target.value as IqcRunSource | "")}>
                  <option value="">Tất cả nguồn</option>
                  <option value="MANUAL">Nhập tay</option>
                  <option value="EXCEL">Excel</option>
                  <option value="LIS_AUTO">LIS</option>
                  <option value="ANALYZER_AUTO">Máy XN</option>
                </Select>
              </label>
              <label className="grid min-w-0 gap-1 text-xs">Trạng thái
                <Select value={historyStatus} className="text-base sm:text-sm" onChange={(event) => setHistoryStatus(event.target.value as IqcRunStatus | "")}>
                  <option value="">Tất cả trạng thái</option>
                  {(["PASS", "WARNING", "REJECT"] as const).map((status) =>
                    <option key={status} value={status}>{IQC_STATUS_META[status].label}</option>)}
                </Select>
              </label>
            </>
          ) : !automatic && (
            <>
              <label className="grid min-w-0 gap-1 text-xs">Ngày chạy
                <Input type="date" value={runDate} max={today} className="min-w-0 text-base tabular-nums sm:text-sm" onChange={(event) => setRunDate(event.target.value)} />
              </label>
              <div className="flex flex-wrap items-end gap-2">
                <label className="grid min-w-0 gap-1 text-xs">Giờ chạy {time ? "" : "(tự động)"}
                  <Input type="time" step="1" value={time} className="min-w-0 text-base tabular-nums sm:text-sm"
                    onChange={(event) => setTime(event.target.value)} />
                </label>
                <Button type="button" size="sm" variant="outline" onClick={() => setTime(time ? "" : vietnamNowTimeHm())}>
                  {time ? "Dùng giờ tự động" : "Đặt giờ"}
                </Button>
              </div>
              <label className="inline-flex min-h-8 cursor-pointer items-center gap-2 self-end py-1 text-xs [@media(pointer:coarse)]:min-h-11">
                <input type="checkbox" className="size-4 accent-primary" checked={acrossLevel} onChange={(event) => setAcrossLevel(event.target.checked)} />
                Kiểm tra vi phạm liên mức
              </label>
            </>
          )}
        </fieldset>
      </search>

      {historyMode ? (
        !rangeValid ? <p role="alert" className="text-sm text-destructive">Chọn khoảng ngày hợp lệ.</p>
          : history.isPending ? <p role="status" className="text-sm">Đang tải lịch sử…</p>
          : history.isError && !history.data ? <p role="alert" className="text-sm text-destructive">{history.error.message}</p>
          : <>
              <IqcHistory items={history.data?.pages.flatMap((page) => page.items) ?? []}
                next={history.hasNextPage ? () => { if (!history.isFetching) void history.fetchNextPage(); } : undefined}
                loadingNext={history.isFetchingNextPage} hasCapaModule={hasCapaModule} onOpenCharts={onOpenCharts} />
              {history.isFetchNextPageError && <p role="alert" className="text-sm text-destructive">{history.error?.message}</p>}
            </>
      ) : (
        <>
          <div className="flex flex-wrap gap-1" role="group" aria-label="Nguồn nhập">
            {sources.map(([key, label]) => (
              <Button key={key} type="button" size="sm" aria-pressed={source === key}
                variant={source === key ? "default" : "outline"} disabled={busy}
                onClick={() => setSource(key)}>{label}</Button>
            ))}
          </div>
          {chains.isError && <p role="alert" className="text-sm text-destructive">{chains.error.message}</p>}
          {source === "LIS_AUTO" || source === "ANALYZER_AUTO" ? (
            <IqcStaging key={source} source={source} filters={filters}
              hasCapaModule={hasCapaModule} canManage={canManageIqc} onBusy={setBusy} />
          ) : !runDate ? <p className="text-sm text-muted-foreground">Chọn ngày chạy.</p>
            : chains.isPending ? <p role="status" className="text-sm">Đang tải xét nghiệm và lô QC…</p>
            : !filters.equipment_id ? <p className="text-sm text-muted-foreground">Chọn máy xét nghiệm để nhập kết quả IQC.</p>
            : <IqcWorklist key={`${filters.equipment_id}:${runDate}`} source={source} machineChains={machineChains}
                scopedChains={scopedChains} runDate={runDate} time={time} acrossLevel={acrossLevel}
                onBusy={setBusy} hasCapaModule={hasCapaModule}
                onFullMachine={() => setFilters({ equipment_id: filters.equipment_id })}
                onConfigure={canManageIqc ? setStepTarget : undefined} />}
          {canManageIqc && <StepTargetDrawer open={stepTarget !== null} chain={stepTarget}
            defaultDate={runDate} onClose={() => setStepTarget(null)} />}
        </>
      )}
    </div>
  );
}
