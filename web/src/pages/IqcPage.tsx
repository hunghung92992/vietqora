import * as React from "react";
import { Link } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  AlertTriangle,
  CalendarClock,
  CheckCircle2,
  Eye,
  Filter,
  Layers,
  Loader2,
  PackagePlus,
  RefreshCw,
  ShieldAlert,
  Sliders,
} from "lucide-react";

import {
  LeveyJenningsChart,
  type LeveyJenningsPoint,
  type QcEvalStatus,
} from "@/components/charts/LeveyJenningsChart";
import {
  DEMO_CHAIN_INFO,
  DEMO_MEASUREMENTS,
  daysAgoIsoDate,
  findActiveControlLimit,
  formatChainLabel,
  getLotExpiryInfo,
  roundHalfUp,
  todayIsoDate,
} from "@/components/iqc/iqc-helpers";
import { MeasurementEntryCard } from "@/components/iqc/MeasurementEntryCard";
import {
  QuickCreateModal,
  type QuickCreateTab,
} from "@/components/iqc/QuickCreateModal";
import { ViolationsPanel } from "@/components/iqc/ViolationsPanel";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAuth } from "@/contexts/auth-context";
import {
  ApiError,
  apiClient,
  type IqcAnalyteDto,
  type IqcInstrumentDto,
  type IqcMaterialDto,
  type IqcMethodDto,
  type MeasurementPointDto,
} from "@/lib/api";
import { cn } from "@/lib/utils";

const SELECT_CLASS =
  "flex h-9 w-full rounded-md border border-input bg-card px-3 py-1 text-sm shadow-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

function toChartStatus(status: string): QcEvalStatus {
  if (status === "PASS" || status === "WARNING" || status === "REJECTION") {
    return status;
  }
  return "PENDING";
}

function mapMeasurementsToChartPoints(
  items: MeasurementPointDto[],
): LeveyJenningsPoint[] {
  return items.map((m) => ({
    id: m.id,
    runLabel: `${m.run_date.slice(5)} #${m.run_index}`,
    runDate: m.run_date,
    runIndex: m.run_index,
    levelNo: m.level_no,
    value: m.measured_value,
    sdi: m.sdi,
    plotSdi: m.plot_sdi,
    status: toChartStatus(m.eval_status),
    rules: m.rules,
    lotCode: m.lot_code,
    isExcluded: m.is_excluded_from_stats,
    correctiveNote: m.corrective_note,
  }));
}

export function IqcPage() {
  const { session } = useAuth();
  const queryClient = useQueryClient();
  const tokenKey = session?.access_token ?? "anon";
  const pointsTableTitleId = React.useId();

  // Filter state
  const [instrumentFilter, setInstrumentFilter] = React.useState("");
  const [analyteFilter, setAnalyteFilter] = React.useState("");
  const [selectedChainId, setSelectedChainId] = React.useState("");
  const [selectedLotId, setSelectedLotId] = React.useState("");
  const [levelFilter, setLevelFilter] = React.useState<string>("1");
  const [fromDate, setFromDate] = React.useState(daysAgoIsoDate(30));
  const [toDate, setToDate] = React.useState(todayIsoDate());
  const [chartMode, setChartMode] = React.useState<"value" | "sdi">("value");
  const [previewDemo, setPreviewDemo] = React.useState(false);

  // Quick-create modal state
  const [quickModalOpen, setQuickModalOpen] = React.useState(false);
  const [quickModalTab, setQuickModalTab] = React.useState<QuickCreateTab>("lot");

  // 1. Catalog queries
  const analytesQuery = useQuery({
    queryKey: ["iqc-analytes", tokenKey],
    queryFn: () => apiClient.listIqcAnalytes(),
    retry: 0,
  });

  const instrumentsQuery = useQuery({
    queryKey: ["iqc-instruments", tokenKey],
    queryFn: () => apiClient.listIqcInstruments(),
    retry: 0,
  });

  const methodsQuery = useQuery({
    queryKey: ["iqc-methods", tokenKey],
    queryFn: () => apiClient.listIqcMethods(),
    retry: 0,
  });

  const materialsQuery = useQuery({
    queryKey: ["iqc-materials", tokenKey],
    queryFn: () => apiClient.listIqcMaterials(),
    retry: 0,
  });

  const lotsQuery = useQuery({
    queryKey: ["iqc-lots", tokenKey],
    queryFn: () => apiClient.listIqcLots(),
    retry: 0,
  });

  const chainsQuery = useQuery({
    queryKey: ["iqc-chains", tokenKey],
    queryFn: () => apiClient.listIqcChains(),
    retry: 0,
  });

  const analytes = analytesQuery.data ?? [];
  const instruments = instrumentsQuery.data ?? [];
  const methods = methodsQuery.data ?? [];
  const materials = materialsQuery.data ?? [];
  const allLots = lotsQuery.data ?? [];
  const allChains = chainsQuery.data ?? [];

  const analyteMap = React.useMemo(
    () => new Map<string, IqcAnalyteDto>(analytes.map((a) => [a.id, a])),
    [analytes],
  );
  const instrumentMap = React.useMemo(
    () => new Map<string, IqcInstrumentDto>(instruments.map((i) => [i.id, i])),
    [instruments],
  );
  const methodMap = React.useMemo(
    () => new Map<string, IqcMethodDto>(methods.map((m) => [m.id, m])),
    [methods],
  );
  const materialMap = React.useMemo(
    () => new Map<string, IqcMaterialDto>(materials.map((m) => [m.id, m])),
    [materials],
  );

  const chainLabelMap = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const c of allChains) {
      map.set(
        c.id,
        formatChainLabel(c, analyteMap, instrumentMap, methodMap, materialMap),
      );
    }
    return map;
  }, [allChains, analyteMap, instrumentMap, methodMap, materialMap]);

  // Filter chains by instrument & analyte
  const filteredChains = React.useMemo(() => {
    return allChains.filter((c) => {
      if (instrumentFilter && c.instrument_id !== instrumentFilter) return false;
      if (analyteFilter && c.analyte_id !== analyteFilter) return false;
      return true;
    });
  }, [allChains, instrumentFilter, analyteFilter]);

  // Keep selectedChainId valid whenever filteredChains updates
  React.useEffect(() => {
    if (filteredChains.length === 0) {
      if (selectedChainId) setSelectedChainId("");
      return;
    }
    if (!filteredChains.some((c) => c.id === selectedChainId)) {
      const preferred = filteredChains.find((c) => c.is_active) ?? filteredChains[0];
      setSelectedChainId(preferred.id);
    }
  }, [filteredChains, selectedChainId]);

  const selectedChain = React.useMemo(
    () => filteredChains.find((c) => c.id === selectedChainId) ?? null,
    [filteredChains, selectedChainId],
  );

  // Lots belonging to the selected chain's material
  const chainLots = React.useMemo(() => {
    if (!selectedChain) return allLots;
    return allLots.filter((lot) => lot.qc_material_id === selectedChain.qc_material_id);
  }, [allLots, selectedChain]);

  React.useEffect(() => {
    if (!selectedLotId) return;
    if (!chainLots.some((l) => l.id === selectedLotId)) {
      setSelectedLotId("");
    }
  }, [chainLots, selectedLotId]);

  const selectedLot = React.useMemo(
    () => chainLots.find((l) => l.id === selectedLotId) ?? null,
    [chainLots, selectedLotId],
  );

  const parsedLevelFilter =
    levelFilter === "ALL" ? undefined : Number.parseInt(levelFilter, 10);

  // 2. Chain-scoped operational queries
  const controlLimitsQuery = useQuery({
    queryKey: ["iqc-control-limits", selectedChain?.id ?? "", selectedLotId],
    queryFn: () =>
      apiClient.listControlLimits(selectedChain!.id, selectedLotId || undefined),
    enabled: Boolean(selectedChain?.id),
    retry: 0,
  });

  const westgardConfigQuery = useQuery({
    queryKey: ["iqc-westgard-config", selectedChain?.id ?? ""],
    queryFn: () => apiClient.getWestgardConfig(selectedChain!.id),
    enabled: Boolean(selectedChain?.id),
    retry: 0,
  });

  const measurementsQuery = useQuery({
    queryKey: [
      "iqc-measurements",
      selectedChain?.id ?? "",
      fromDate,
      toDate,
      selectedLotId,
      levelFilter,
    ],
    queryFn: () =>
      apiClient.listMeasurements(selectedChain!.id, {
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
        lot_id: selectedLotId || undefined,
        level_no: parsedLevelFilter,
      }),
    enabled: Boolean(selectedChain?.id),
    retry: 0,
  });

  const selectedAnalyte = selectedChain ? analyteMap.get(selectedChain.analyte_id) : undefined;
  const selectedInstrument = selectedChain
    ? instrumentMap.get(selectedChain.instrument_id)
    : undefined;
  const selectedMethod = selectedChain ? methodMap.get(selectedChain.method_id) : undefined;
  const selectedMaterial = selectedChain
    ? materialMap.get(selectedChain.qc_material_id)
    : undefined;

  const controlLimits = controlLimitsQuery.data ?? [];
  const activeControlLimit = React.useMemo(
    () =>
      findActiveControlLimit(
        controlLimits,
        selectedLotId || chainLots[0]?.id,
        parsedLevelFilter ?? 1,
      ),
    [controlLimits, selectedLotId, chainLots, parsedLevelFilter],
  );

  const primaryCatalogError =
    chainsQuery.error instanceof ApiError ? chainsQuery.error : null;
  const isCatalogLoading =
    chainsQuery.isPending && !primaryCatalogError;

  const useDemoData = previewDemo && !selectedChain;

  const liveMeasurements = measurementsQuery.data ?? [];
  const displayedMeasurements = useDemoData ? DEMO_MEASUREMENTS : liveMeasurements;
  const chartPoints = React.useMemo(
    () => mapMeasurementsToChartPoints(displayedMeasurements),
    [displayedMeasurements],
  );

  const effectiveMean = useDemoData
    ? DEMO_CHAIN_INFO.mean
    : activeControlLimit?.mean;
  const effectiveSd = useDemoData ? DEMO_CHAIN_INFO.sd : activeControlLimit?.sd;
  const effectiveUnit = useDemoData
    ? DEMO_CHAIN_INFO.unit
    : (selectedAnalyte?.unit ?? "");
  const effectiveTitle = useDemoData
    ? DEMO_CHAIN_INFO.analyteName
    : selectedAnalyte
      ? `${selectedAnalyte.name} (${selectedAnalyte.code})`
      : "Nội kiểm IQC";

  // Automatically switch to SDI if viewing all levels together or if no control limit exists
  const resolvedChartMode: "value" | "sdi" =
    chartMode === "value" &&
    (parsedLevelFilter !== undefined || useDemoData) &&
    effectiveMean !== undefined &&
    effectiveSd !== undefined &&
    effectiveSd > 0
      ? "value"
      : "sdi";

  // KPI stats
  const totalPoints = displayedMeasurements.length;
  const passCount = displayedMeasurements.filter((p) => p.eval_status === "PASS").length;
  const warningCount = displayedMeasurements.filter((p) => p.eval_status === "WARNING").length;
  const rejectionCount = displayedMeasurements.filter(
    (p) => p.eval_status === "REJECTION",
  ).length;
  const passRate = totalPoints > 0 ? roundHalfUp((passCount / totalPoints) * 100, 1) : "—";
  const cvPct =
    effectiveMean && effectiveSd && effectiveMean !== 0
      ? roundHalfUp((effectiveSd / Math.abs(effectiveMean)) * 100, 2)
      : null;

  const lotExpiry = selectedLot ? getLotExpiryInfo(selectedLot) : null;
  const wgConfig = westgardConfigQuery.data;

  const handleRefreshAll = () => {
    queryClient.invalidateQueries({ queryKey: ["iqc-analytes"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-instruments"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-methods"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-materials"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-lots"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-chains"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-control-limits"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-westgard-config"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-measurements"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-violations"] });
  };

  const openQuickModal = (tab: QuickCreateTab) => {
    setQuickModalTab(tab);
    setQuickModalOpen(true);
  };

  const isAnyFetching =
    chainsQuery.isFetching ||
    measurementsQuery.isFetching ||
    controlLimitsQuery.isFetching;

  const levelsCount = selectedMaterial?.levels_count ?? 3;

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-2xl font-bold tracking-tight text-foreground">
              Nội kiểm IQC Nâng cao
            </h1>
            <Badge variant="outline" className="font-mono text-xs">
              MOD-003
            </Badge>
            {useDemoData ? (
              <Badge variant="warning" className="text-xs">
                Chế độ mô phỏng CLSI C24
              </Badge>
            ) : null}
          </div>
          <p className="mt-1 text-sm text-muted-foreground">
            Biểu đồ Levey-Jennings chuẩn CLSI C24, đánh giá đa quy tắc Westgard (12 quy tắc + 7T /
            Across-Level) và quản lý khắc phục / CAPA theo ISO 15189.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => openQuickModal("lot")}
          >
            <PackagePlus className="size-3.5" aria-hidden="true" />
            <span>Tạo lô QC</span>
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => openQuickModal("chain")}
          >
            <Layers className="size-3.5" aria-hidden="true" />
            <span>Tạo chuỗi QC</span>
          </Button>
          {selectedChain ? (
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => openQuickModal("limit")}
            >
              <Sliders className="size-3.5" aria-hidden="true" />
              <span>Ngưỡng Mean/SD</span>
            </Button>
          ) : null}
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={handleRefreshAll}
            disabled={isAnyFetching}
          >
            <RefreshCw
              className={cn("size-3.5", isAnyFetching && "animate-spin")}
              aria-hidden="true"
            />
            <span>Đồng bộ</span>
          </Button>
        </div>
      </div>

      {/* API auth / empty catalog banner */}
      {primaryCatalogError ? (
        <Alert variant={primaryCatalogError.isUnauthorized ? "warning" : "destructive"}>
          <AlertTriangle aria-hidden="true" />
          <AlertTitle>
            {primaryCatalogError.isUnauthorized
              ? "Chưa đăng nhập phiên làm việc"
              : `Lỗi kết nối API (${primaryCatalogError.code})`}
          </AlertTitle>
          <AlertDescription className="mt-1 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <span>{primaryCatalogError.detail}</span>
            <div className="flex flex-wrap items-center gap-2 shrink-0">
              {primaryCatalogError.isUnauthorized ? (
                <Button asChild size="sm">
                  <Link to="/login">Đăng nhập ngay</Link>
                </Button>
              ) : null}
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setPreviewDemo((prev) => !prev)}
              >
                <Eye className="size-3.5" aria-hidden="true" />
                <span>{previewDemo ? "Ẩn mô phỏng" : "Xem mô phỏng CLSI C24"}</span>
              </Button>
            </div>
          </AlertDescription>
        </Alert>
      ) : !isCatalogLoading && allChains.length === 0 ? (
        <Alert variant="warning">
          <AlertTriangle aria-hidden="true" />
          <AlertTitle>Phòng xét nghiệm chưa có chuỗi IQC nào</AlertTitle>
          <AlertDescription className="mt-1 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <span>
              Hãy tạo chuỗi QC mới (Xét nghiệm + Thiết bị + Phương pháp + Vật liệu QC) để bắt đầu
              nhập điểm nội kiểm và theo dõi Levey-Jennings.
            </span>
            <div className="flex flex-wrap items-center gap-2 shrink-0">
              <Button
                type="button"
                size="sm"
                onClick={() => openQuickModal("chain")}
              >
                <Layers className="size-3.5" aria-hidden="true" />
                <span>Tạo chuỗi QC đầu tiên</span>
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setPreviewDemo((prev) => !prev)}
              >
                <Eye className="size-3.5" aria-hidden="true" />
                <span>{previewDemo ? "Ẩn mô phỏng" : "Xem mô phỏng CLSI C24"}</span>
              </Button>
            </div>
          </AlertDescription>
        </Alert>
      ) : null}

      {/* Filter Bar (<search> semantic landmark) */}
      <Card>
        <CardHeader className="border-b pb-3 pt-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle className="flex items-center gap-2 text-sm font-semibold">
              <Filter className="size-4 text-primary" aria-hidden="true" />
              <span>Bộ lọc Thiết bị · Xét nghiệm · Chuỗi QC · Lô QC</span>
            </CardTitle>
            {lotExpiry ? (
              <Badge variant={lotExpiry.variant} className="gap-1.5">
                <CalendarClock className="size-3.5" aria-hidden="true" />
                <span>
                  {lotExpiry.isOpenExpiry ? "Open Expiry:" : "Closed Expiry:"} {lotExpiry.label}
                </span>
              </Badge>
            ) : null}
          </div>
        </CardHeader>

        <CardContent className="pt-4">
          <search aria-label="Lọc dữ liệu nội kiểm IQC">
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-6">
              {/* Instrument */}
              <div className="space-y-1.5">
                <Label htmlFor="iqc-filter-instrument" className="text-xs">
                  Thiết bị
                </Label>
                <select
                  id="iqc-filter-instrument"
                  name="instrument_id"
                  className={SELECT_CLASS}
                  value={instrumentFilter}
                  onChange={(e) => setInstrumentFilter(e.target.value)}
                >
                  <option value="">Tất cả thiết bị ({instruments.length})</option>
                  {instruments.map((inst) => (
                    <option key={inst.id} value={inst.id}>
                      {inst.code} — {inst.name}
                    </option>
                  ))}
                </select>
              </div>

              {/* Analyte */}
              <div className="space-y-1.5">
                <Label htmlFor="iqc-filter-analyte" className="text-xs">
                  Xét nghiệm
                </Label>
                <select
                  id="iqc-filter-analyte"
                  name="analyte_id"
                  className={SELECT_CLASS}
                  value={analyteFilter}
                  onChange={(e) => setAnalyteFilter(e.target.value)}
                >
                  <option value="">Tất cả xét nghiệm ({analytes.length})</option>
                  {analytes.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.code} — {a.name}
                    </option>
                  ))}
                </select>
              </div>

              {/* Chain */}
              <div className="space-y-1.5 lg:col-span-2">
                <Label htmlFor="iqc-filter-chain" className="text-xs">
                  Chuỗi QC ({filteredChains.length})
                </Label>
                <select
                  id="iqc-filter-chain"
                  name="chain_id"
                  className={SELECT_CLASS}
                  value={selectedChainId}
                  onChange={(e) => setSelectedChainId(e.target.value)}
                  disabled={filteredChains.length === 0}
                >
                  {filteredChains.length === 0 ? (
                    <option value="">Không có chuỗi phù hợp</option>
                  ) : (
                    filteredChains.map((c) => (
                      <option key={c.id} value={c.id}>
                        {chainLabelMap.get(c.id) ?? c.id}
                        {!c.is_active ? " [Ngưng]" : ""}
                      </option>
                    ))
                  )}
                </select>
              </div>

              {/* Lot */}
              <div className="space-y-1.5">
                <Label htmlFor="iqc-filter-lot" className="text-xs">
                  Lô QC ({chainLots.length})
                </Label>
                <select
                  id="iqc-filter-lot"
                  name="lot_id"
                  className={SELECT_CLASS}
                  value={selectedLotId}
                  onChange={(e) => setSelectedLotId(e.target.value)}
                >
                  <option value="">Tất cả lô</option>
                  {chainLots.map((lot) => (
                    <option key={lot.id} value={lot.id}>
                      {lot.lot_code} ({lot.status})
                    </option>
                  ))}
                </select>
              </div>

              {/* Level */}
              <div className="space-y-1.5">
                <Label htmlFor="iqc-filter-level" className="text-xs">
                  Mức QC
                </Label>
                <select
                  id="iqc-filter-level"
                  name="level_no"
                  className={SELECT_CLASS}
                  value={levelFilter}
                  onChange={(e) => setLevelFilter(e.target.value)}
                >
                  <option value="ALL">Tất cả mức (SDI)</option>
                  {Array.from({ length: Math.min(3, Math.max(1, levelsCount)) }, (_, i) => i + 1).map(
                    (lvl) => (
                      <option key={lvl} value={String(lvl)}>
                        Mức {lvl}
                      </option>
                    ),
                  )}
                </select>
              </div>
            </div>

            {/* Date range row */}
            <div className="mt-3 flex flex-wrap items-end justify-between gap-3 border-t pt-3">
              <div className="flex flex-wrap items-end gap-3">
                <div className="space-y-1">
                  <Label htmlFor="iqc-filter-from" className="text-xs">
                    Từ ngày
                  </Label>
                  <Input
                    id="iqc-filter-from"
                    name="from_date"
                    type="date"
                    value={fromDate}
                    onChange={(e) => setFromDate(e.target.value)}
                    className="h-8 w-40 text-xs"
                  />
                </div>
                <div className="space-y-1">
                  <Label htmlFor="iqc-filter-to" className="text-xs">
                    Đến ngày
                  </Label>
                  <Input
                    id="iqc-filter-to"
                    name="to_date"
                    type="date"
                    value={toDate}
                    onChange={(e) => setToDate(e.target.value)}
                    className="h-8 w-40 text-xs"
                  />
                </div>
                <div className="flex items-center gap-1.5">
                  {[
                    { label: "7 ngày", days: 7 },
                    { label: "30 ngày", days: 30 },
                    { label: "90 ngày", days: 90 },
                  ].map((preset) => (
                    <Button
                      key={preset.days}
                      type="button"
                      size="sm"
                      variant="ghost"
                      className="h-8 px-2.5 text-xs"
                      onClick={() => {
                        setFromDate(daysAgoIsoDate(preset.days));
                        setToDate(todayIsoDate());
                      }}
                    >
                      {preset.label}
                    </Button>
                  ))}
                </div>
              </div>

              {wgConfig ? (
                <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                  <span>Westgard:</span>
                  <Badge variant="secondary" className="font-mono text-[11px]">
                    {wgConfig.enabled_rules.length > 0
                      ? `${wgConfig.enabled_rules.length} quy tắc`
                      : "12 quy tắc chuẩn"}
                  </Badge>
                  <Badge variant="outline" className="font-mono text-[11px]">
                    {wgConfig.westgard_scope_mode}
                  </Badge>
                </div>
              ) : null}
            </div>
          </search>
        </CardContent>
      </Card>

      {/* KPI Metrics Row */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Ngưỡng kiểm soát (Mean ± SD)</CardDescription>
            <CardTitle className="text-xl font-bold tabular-nums">
              {effectiveMean !== undefined && effectiveSd !== undefined ? (
                <>
                  {roundHalfUp(effectiveMean, 2)} ± {roundHalfUp(effectiveSd, 2)}{" "}
                  <span className="text-sm font-normal text-muted-foreground">
                    {effectiveUnit}
                  </span>
                </>
              ) : (
                <span className="text-base font-medium text-muted-foreground">
                  Chưa thiết lập
                </span>
              )}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground tabular-nums">
            {cvPct ? (
              <>
                CV mục tiêu: <strong className="text-foreground">{cvPct}%</strong>
                {activeControlLimit ? ` • Hiệu lực từ ${activeControlLimit.effective_from}` : ""}
              </>
            ) : (
              "Chọn 1 mức QC có khoảng kiểm soát hiệu lực"
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Tỷ lệ đạt (PASS)</CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl font-bold text-emerald-700 tabular-nums">
              <CheckCircle2 className="size-5" aria-hidden="true" />
              {passRate === "—" ? "—" : `${passRate}%`}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground tabular-nums">
            {passCount}/{totalPoints} điểm đo đạt chuẩn trong giai đoạn lọc
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Cảnh báo Westgard (WARNING)</CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl font-bold text-amber-700 tabular-nums">
              <AlertTriangle className="size-5" aria-hidden="true" />
              {warningCount}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Quy tắc cảnh báo sớm (1_2s) cần theo dõi sát
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Vi phạm loại bỏ (REJECTION)</CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl font-bold text-destructive tabular-nums">
              <ShieldAlert className="size-5" aria-hidden="true" />
              {rejectionCount}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {rejectionCount > 0
              ? "Yêu cầu Hard-Lock chặn trả KQ & ghi nhận CAPA"
              : "Không có lỗi hệ thống / ngẫu nhiên nghiêm trọng"}
          </CardContent>
        </Card>
      </div>

      {/* Main Workspace: Levey-Jennings Chart (8 cols) + Quick Entry Form (4 cols) */}
      <div className="grid gap-6 xl:grid-cols-12">
        <Card className="xl:col-span-8">
          <CardHeader className="flex flex-col gap-3 border-b pb-4 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <Activity className="size-4 text-primary" aria-hidden="true" />
                <span>Biểu đồ Levey-Jennings — {effectiveTitle}</span>
              </CardTitle>
              <CardDescription className="mt-1">
                {useDemoData ? (
                  <>
                    Thiết bị: <strong>{DEMO_CHAIN_INFO.instrumentName}</strong> • Phương pháp:{" "}
                    <strong>{DEMO_CHAIN_INFO.methodName}</strong> • Lô:{" "}
                    <span className="font-mono">{DEMO_CHAIN_INFO.lotCode}</span>
                  </>
                ) : selectedChain ? (
                  <>
                    Thiết bị: <strong>{selectedInstrument?.name ?? "—"}</strong> • Phương pháp:{" "}
                    <strong>{selectedMethod?.name ?? "—"}</strong> • Vật liệu:{" "}
                    <strong>{selectedMaterial?.name ?? "—"}</strong>
                  </>
                ) : (
                  "Chọn chuỗi QC để hiển thị biểu đồ kiểm soát chất lượng."
                )}
              </CardDescription>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <div className="inline-flex rounded-md border bg-muted/40 p-0.5 text-xs">
                <button
                  type="button"
                  onClick={() => setChartMode("value")}
                  disabled={
                    (!useDemoData && parsedLevelFilter === undefined) ||
                    effectiveMean === undefined ||
                    effectiveSd === undefined
                  }
                  className={cn(
                    "rounded px-2.5 py-1 font-medium transition-colors disabled:opacity-45",
                    resolvedChartMode === "value"
                      ? "bg-card text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  Giá trị thực
                </button>
                <button
                  type="button"
                  onClick={() => setChartMode("sdi")}
                  className={cn(
                    "rounded px-2.5 py-1 font-medium transition-colors",
                    resolvedChartMode === "sdi"
                      ? "bg-card text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  SDI (Z-score)
                </button>
              </div>
            </div>
          </CardHeader>

          <CardContent className="pt-4 space-y-3">
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <Badge variant="success">● Đạt (PASS)</Badge>
              <Badge variant="warning">▲ Cảnh báo (WARNING)</Badge>
              <Badge variant="destructive">◆ Loại bỏ (REJECTION)</Badge>
              <Badge variant="secondary">■ Chờ đánh giá (PENDING)</Badge>
            </div>

            {measurementsQuery.isPending && selectedChain ? (
              <div className="flex h-[420px] items-center justify-center gap-2 text-sm text-muted-foreground">
                <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
                <span>Đang tải dữ liệu biểu đồ Levey-Jennings…</span>
              </div>
            ) : measurementsQuery.error instanceof ApiError ? (
              <Alert variant="destructive">
                <AlertTriangle aria-hidden="true" />
                <AlertTitle>{measurementsQuery.error.code}</AlertTitle>
                <AlertDescription>{measurementsQuery.error.detail}</AlertDescription>
              </Alert>
            ) : chartPoints.length === 0 ? (
              <div className="flex h-[360px] flex-col items-center justify-center gap-2 rounded-lg border border-dashed bg-muted/20 p-6 text-center">
                <Activity className="size-7 text-muted-foreground/70" aria-hidden="true" />
                <p className="text-sm font-medium text-foreground">
                  Chưa có điểm đo IQC nào trong bộ lọc hiện tại
                </p>
                <p className="max-w-md text-xs text-muted-foreground">
                  Nhập kết quả ở khung bên phải hoặc mở rộng khoảng thời gian lọc để xem biểu đồ
                  Levey-Jennings.
                </p>
              </div>
            ) : (
              <LeveyJenningsChart
                title={effectiveTitle}
                unit={effectiveUnit}
                mode={resolvedChartMode}
                mean={effectiveMean}
                sd={effectiveSd}
                points={chartPoints}
              />
            )}
          </CardContent>
        </Card>

        {/* Measurement Entry Form (4 cols) */}
        <div className="xl:col-span-4">
          <MeasurementEntryCard
            chain={selectedChain}
            unit={selectedAnalyte?.unit ?? ""}
            levelsCount={levelsCount}
            lots={chainLots}
            controlLimits={controlLimits}
            defaultLotId={selectedLotId || chainLots[0]?.id || ""}
            defaultLevelNo={parsedLevelFilter ?? 1}
            onOpenCreateLimit={() => openQuickModal("limit")}
          />
        </div>
      </div>

      {/* Westgard Violations & CAPA Panel */}
      <ViolationsPanel
        chainId={selectedChain?.id}
        fromDate={fromDate}
        toDate={toDate}
        chainLabelMap={chainLabelMap}
        enabled={!primaryCatalogError}
      />

      {/* Measurement History Table */}
      <Card>
        <CardHeader className="border-b pb-4">
          <CardTitle id={pointsTableTitleId} className="text-base">
            Chi tiết điểm đo nội kiểm ({displayedMeasurements.length})
          </CardTitle>
          <CardDescription>
            Hiển thị làm tròn <code className="font-mono text-xs">ROUND_HALF_UP</code>; chỉ lưu
            mã lô QC ẩn danh, không lưu PII bệnh nhân.
          </CardDescription>
        </CardHeader>
        <CardContent className="pt-4">
          {displayedMeasurements.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted-foreground">
              Không có điểm đo nào để hiển thị.
            </p>
          ) : (
            <div
              tabIndex={0}
              role="region"
              aria-labelledby={pointsTableTitleId}
              className="iqc-table-wrapper rounded-md border"
            >
              <table className="w-full min-w-[740px] border-separate border-spacing-0 text-sm">
                <thead className="bg-muted/90 backdrop-blur">
                  <tr className="text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="border-b px-3 py-2.5">
                      Ngày chạy
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-center">
                      Lượt
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Lô QC
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-center">
                      Mức
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-right">
                      Giá trị {effectiveUnit ? `(${effectiveUnit})` : ""}
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-right">
                      SDI
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Trạng thái
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Quy tắc Westgard
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Ghi chú khắc phục
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y bg-card">
                  {[...displayedMeasurements].reverse().map((m) => (
                    <tr
                      key={m.id}
                      className={cn(
                        "hover:bg-muted/35",
                        m.is_excluded_from_stats && "opacity-65",
                      )}
                    >
                      <th
                        scope="row"
                        className="whitespace-nowrap px-3 py-2 text-left font-mono text-xs font-medium text-foreground tabular-nums"
                      >
                        {m.run_date}
                      </th>
                      <td className="px-3 py-2 text-center font-mono text-xs tabular-nums">
                        #{m.run_index}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 font-mono text-xs text-muted-foreground">
                        {m.lot_code}
                      </td>
                      <td className="px-3 py-2 text-center font-mono text-xs tabular-nums">
                        L{m.level_no}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 text-right font-mono text-xs font-semibold tabular-nums">
                        {roundHalfUp(m.measured_value, 2)}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 text-right font-mono text-xs tabular-nums">
                        {m.sdi >= 0 ? "+" : ""}
                        {roundHalfUp(m.sdi, 2)}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2">
                        <Badge
                          variant={
                            m.eval_status === "REJECTION"
                              ? "destructive"
                              : m.eval_status === "WARNING"
                                ? "warning"
                                : m.eval_status === "PASS"
                                  ? "success"
                                  : "secondary"
                          }
                        >
                          {m.eval_status}
                        </Badge>
                        {m.is_excluded_from_stats ? (
                          <span className="ml-1.5 text-[10px] font-medium text-muted-foreground">
                            (Loại TK)
                          </span>
                        ) : null}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 font-mono text-xs">
                        {m.rules.length > 0 ? m.rules.join(", ") : "—"}
                      </td>
                      <td className="max-w-[220px] truncate px-3 py-2 text-xs text-muted-foreground">
                        {m.corrective_note ?? "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>

      {/* Quick Create Modal (Lot / Chain / Control Limit) */}
      <QuickCreateModal
        open={quickModalOpen}
        initialTab={quickModalTab}
        onClose={() => setQuickModalOpen(false)}
        analytes={analytes}
        instruments={instruments}
        methods={methods}
        materials={materials}
        lots={allLots}
        selectedChain={selectedChain}
        selectedLotId={selectedLotId}
        onCreatedLot={(lot) => setSelectedLotId(lot.id)}
        onCreatedChain={(chain) => {
          setInstrumentFilter("");
          setAnalyteFilter("");
          setSelectedChainId(chain.id);
        }}
      />
    </div>
  );
}
