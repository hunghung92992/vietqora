import * as React from "react";
import { Link } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  AlertCircle,
  AlertTriangle,
  Check,
  ChevronDown,
  ExternalLink,
  GitCommitHorizontal,
  Info,
  Layers,
  Loader2,
  Lock,
  RefreshCw,
  SlidersHorizontal,
} from "lucide-react";

import {
  IQC_STATUS_META,
  type LinkedCapaInfo,
  findBatchCapaFromPoints,
  findLinkedCapa,
  formatDateTimeVn,
  formatDateVn,
  formatRuleBadgeLabel,
  formatTeaCompact,
  formatZScore,
  normalizeRunStatus,
  shiftIsoDate,
  vietnamTodayIso,
} from "@/components/mod003_iqc/constants";
import {
  type ChartSeriesInput,
  LEVEL_STYLES,
  type LevelNumber,
  type LotVisualStyle,
  MAX_CHART_CHAIN_BATCH,
  type PlottedIqcPoint,
  analyzeStepCompatibility,
  assignLotVisualStyles,
  buildSeriesNames,
  computeSeriesSummaryStats,
  detectOverlappingLotDisparity,
  formatClinicalNumber,
} from "@/components/mod003_iqc/chart-multi-utils";
import { IqcChartsCanvas } from "@/components/mod003_iqc/IqcChartsCanvas";
import type { IqcSharedSelection } from "@/components/mod003_iqc/IqcEntryTab";
import {
  IqcPointDetailDrawer,
  type SelectedIqcPointContext,
} from "@/components/mod003_iqc/IqcPointDetailDrawer";
import { StepTargetDrawer } from "@/components/mod003_iqc/StepTargetDrawer";
import { Alert, AlertDescription } from "@/components/ui/alert";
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
import { Select } from "@/components/ui/select";
import { ApiError, apiClient } from "@/lib/api";
import type {
  IqcChartCursorDto,
  IqcChartPointDto,
  IqcChartSeriesDto,
  IqcOperationalChainDto,
  IqcTargetDto,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface IqcChartTabProps {
  isViewer: boolean;
  canWrite: boolean;
  canManageIqc: boolean;
  hasCapaModule: boolean;
  simplified: boolean;
  initialSelection: IqcSharedSelection | null;
}

const EMPTY_CHAINS: IqcOperationalChainDto[] = [];
const ALL_LEVELS: readonly LevelNumber[] = [1, 2, 3];

function LotShapeIcon({
  symbol,
  color,
  className,
}: {
  symbol: LotVisualStyle["symbol"];
  color: string;
  className?: string;
}) {
  return (
    <svg
      viewBox="0 0 14 14"
      className={cn("size-3 shrink-0", className)}
      aria-hidden="true"
    >
      {symbol === "circle" ? (
        <circle cx="7" cy="7" r="4.5" fill={color} />
      ) : symbol === "diamond" ? (
        <polygon points="7,1.5 12.5,7 7,12.5 1.5,7" fill={color} />
      ) : symbol === "triangle" ? (
        <polygon points="7,1.8 12.5,11.8 1.5,11.8" fill={color} />
      ) : (
        <rect x="2.5" y="2.5" width="9" height="9" rx="1" fill={color} />
      )}
    </svg>
  );
}

function LineDashGlyph({
  lineType,
  color,
}: {
  lineType: LotVisualStyle["lineType"];
  color: string;
}) {
  const dashArray =
    lineType === "solid"
      ? undefined
      : lineType === "dashed"
        ? "4 2.5"
        : lineType === "dotted"
          ? "1.5 2.5"
          : "5 2 1.5 2";
  return (
    <svg viewBox="0 0 22 6" className="h-1.5 w-5 shrink-0" aria-hidden="true">
      <line
        x1="1"
        y1="3"
        x2="21"
        y2="3"
        stroke={color}
        strokeWidth="2"
        strokeDasharray={dashArray}
      />
    </svg>
  );
}

export function IqcChartTab({
  isViewer,
  canWrite,
  canManageIqc,
  hasCapaModule,
  simplified,
  initialSelection,
}: IqcChartTabProps) {
  const queryClient = useQueryClient();
  const lotPopoverId = React.useId();
  const lotAnchorName = React.useMemo(
    () => `--iqc-lot-${lotPopoverId.replace(/[^a-zA-Z0-9_-]/g, "")}`,
    [lotPopoverId],
  );
  const [todayVn, setTodayVn] = React.useState<string>(() => vietnamTodayIso());

  // Chế độ biểu đồ: Levey-Jennings (QUANT) | Step Chart (SEMI_QUANT / QUAL)
  const [chartMode, setChartMode] = React.useState<"lj" | "step">(() =>
    initialSelection?.dataType && initialSelection.dataType !== "QUANT"
      ? "step"
      : "lj",
  );
  const [ljScale, setLjScale] = React.useState<"value" | "sdi">("value");
  const [userChoseLjScale, setUserChoseLjScale] = React.useState(false);
  const [stepScale, setStepScale] = React.useState<"raw" | "delta">("raw");
  const [userChoseStepScale, setUserChoseStepScale] = React.useState(false);

  // Bộ lọc khoảng ngày & chuỗi
  const [fromDate, setFromDate] = React.useState<string>(() =>
    shiftIsoDate(initialSelection?.runDate || vietnamTodayIso(), -29),
  );
  const [toDate, setToDate] = React.useState<string>(
    () => initialSelection?.runDate || vietnamTodayIso(),
  );
  const [equipmentId, setEquipmentId] = React.useState<string>(
    initialSelection?.equipmentId ?? "",
  );
  const [selectedTestKey, setSelectedTestKey] = React.useState<string>(() =>
    initialSelection?.equipmentId && initialSelection?.testId
      ? `${initialSelection.equipmentId}::${initialSelection.testId}::${initialSelection.methodName ?? ""}`
      : "",
  );
  const [selectedLevels, setSelectedLevels] = React.useState<LevelNumber[]>(() =>
    initialSelection?.levelNo ? [initialSelection.levelNo] : [],
  );
  const [selectedLotIds, setSelectedLotIds] = React.useState<string[]>(() =>
    initialSelection?.lotId ? [initialSelection.lotId] : [],
  );
  const [allLotsPreferred, setAllLotsPreferred] = React.useState<boolean>(
    () => !initialSelection?.lotId,
  );
  const [hiddenSeries, setHiddenSeries] = React.useState<Set<string>>(
    () => new Set(),
  );
  const [statusAnnouncement, setStatusAnnouncement] = React.useState<string>("");

  // Tự đồng bộ todayVn & toDate khi qua 00:00 giờ Việt Nam (ca trực 24/7)
  React.useEffect(() => {
    const syncMidnight = () => {
      const nowDay = vietnamTodayIso();
      setTodayVn((prevToday) => {
        if (nowDay !== prevToday) {
          setToDate((prevTo) => (prevTo === prevToday ? nowDay : prevTo));
        }
        return nowDay;
      });
    };
    const intervalId = window.setInterval(syncMidnight, 60_000);
    const onVisibility = () => {
      if (document.visibilityState === "visible") syncMidnight();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.clearInterval(intervalId);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);

  // Phân trang cursor bổ sung theo chain_id
  const [extraPagesByChain, setExtraPagesByChain] = React.useState<
    Record<
      string,
      {
        points: IqcChartPointDto[];
        targets: IqcTargetDto[];
        nextCursor: IqcChartCursorDto | null;
      }
    >
  >({});
  const [loadingMore, setLoadingMore] = React.useState(false);
  const [loadMoreError, setLoadMoreError] = React.useState<string | null>(null);
  const loadingMoreRef = React.useRef(false);
  const loadMoreGenRef = React.useRef(0);

  // Drawers
  const [selectedPointCtx, setSelectedPointCtx] =
    React.useState<SelectedIqcPointContext | null>(null);
  const [stepTargetOpen, setStepTargetOpen] = React.useState(false);
  const [sessionCapaByBatch, setSessionCapaByBatch] = React.useState<
    Record<string, LinkedCapaInfo>
  >({});

  // Đồng bộ chính xác Máy, Xét nghiệm, Mức và Lô khi bấm "Xem biểu đồ" từ Tab 1
  React.useEffect(() => {
    if (!initialSelection) return;
    if (initialSelection.dataType) {
      setChartMode(initialSelection.dataType === "QUANT" ? "lj" : "step");
    }
    if (initialSelection.runDate) {
      setToDate(initialSelection.runDate);
      setFromDate(shiftIsoDate(initialSelection.runDate, -29));
    }
    if (initialSelection.equipmentId) setEquipmentId(initialSelection.equipmentId);
    if (initialSelection.equipmentId && initialSelection.testId) {
      setSelectedTestKey(
        `${initialSelection.equipmentId}::${initialSelection.testId}::${initialSelection.methodName ?? ""}`,
      );
    }
    if (initialSelection.levelNo) {
      setSelectedLevels([initialSelection.levelNo]);
    }
    if (initialSelection.lotId) {
      setSelectedLotIds([initialSelection.lotId]);
      setAllLotsPreferred(false);
    } else {
      setAllLotsPreferred(true);
    }
    setUserChoseLjScale(false);
    setUserChoseStepScale(false);
  }, [initialSelection]);

  const dateRangeInvalid = Boolean(fromDate && toDate && fromDate > toDate);

  // Nạp danh sách chuỗi hoạt động tại toDate + các lô lịch sử có dữ liệu trong [fromDate, toDate]
  const chainsQuery = useQuery({
    queryKey: ["mod003-iqc", "active-chains", "chart", fromDate, toDate],
    queryFn: () =>
      apiClient.listActiveIqcChains({
        on: toDate,
        from: !dateRangeInvalid ? fromDate : undefined,
      }),
    enabled: Boolean(toDate),
  });

  const historicalId = initialSelection?.chainId;
  const historicalChain = useQuery({
    queryKey: ["mod003-iqc", "historical-chain", historicalId, toDate],
    queryFn: () =>
      apiClient.listActiveIqcChains({ on: toDate, historical_id: historicalId }),
    enabled: Boolean(historicalId),
  });
  const awaitingHistorical = Boolean(historicalId) && historicalChain.isPending;

  const allChains = React.useMemo(() => {
    const active = chainsQuery.data?.items ?? EMPTY_CHAINS;
    const selected = historicalChain.data?.items[0];
    return selected && !active.some((chain) => chain.id === selected.id)
      ? [...active, selected]
      : active;
  }, [chainsQuery.data, historicalChain.data]);

  const modeChains = React.useMemo(
    () =>
      allChains.filter((c) =>
        chartMode === "lj" ? c.data_type === "QUANT" : c.data_type !== "QUANT",
      ),
    [allChains, chartMode],
  );

  const quantCount = React.useMemo(
    () => allChains.filter((c) => c.data_type === "QUANT").length,
    [allChains],
  );
  const stepCount = React.useMemo(
    () => allChains.filter((c) => c.data_type !== "QUANT").length,
    [allChains],
  );

  // Tầng 1: Máy xét nghiệm
  const equipmentOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const c of modeChains) {
      if (!map.has(c.equipment_id)) map.set(c.equipment_id, c.equipment_name);
    }
    return Array.from(map.entries())
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, "vi"));
  }, [modeChains]);

  React.useEffect(() => {
    if (chainsQuery.isLoading || !chainsQuery.data || awaitingHistorical) return;
    if (equipmentId && !equipmentOptions.some((e) => e.id === equipmentId)) {
      setEquipmentId("");
    }
  }, [
    chainsQuery.isLoading,
    chainsQuery.data,
    awaitingHistorical,
    equipmentOptions,
    equipmentId,
  ]);

  // Tầng 2: Xét nghiệm (theo Máy + Phương pháp)
  const testOptions = React.useMemo(() => {
    const map = new Map<
      string,
      {
        key: string;
        equipment_id: string;
        equipment_name: string;
        test_id: string;
        method_name: string | null;
        code: string;
        name: string;
        data_type: IqcOperationalChainDto["data_type"];
      }
    >();
    for (const c of modeChains) {
      if (equipmentId && c.equipment_id !== equipmentId) continue;
      const key = `${c.equipment_id}::${c.test_id}::${c.method_name ?? ""}`;
      if (!map.has(key)) {
        map.set(key, {
          key,
          equipment_id: c.equipment_id,
          equipment_name: c.equipment_name,
          test_id: c.test_id,
          method_name: c.method_name,
          code: c.test_code,
          name: c.test_name,
          data_type: c.data_type,
        });
      }
    }
    return Array.from(map.values()).sort((a, b) => {
      const cmp = a.code.localeCompare(b.code, "vi");
      if (cmp !== 0) return cmp;
      const eqCmp = a.equipment_name.localeCompare(b.equipment_name, "vi");
      if (eqCmp !== 0) return eqCmp;
      return (a.method_name ?? "").localeCompare(b.method_name ?? "", "vi");
    });
  }, [modeChains, equipmentId]);

  const selectedTestOption = React.useMemo(() => {
    if (testOptions.length === 0) return null;
    if (selectedTestKey) {
      const exact = testOptions.find((t) => t.key === selectedTestKey);
      if (exact) return exact;
    }
    return testOptions[0];
  }, [testOptions, selectedTestKey]);

  React.useEffect(() => {
    if (chainsQuery.isLoading || !chainsQuery.data || awaitingHistorical) return;
    if (!selectedTestOption) {
      if (selectedTestKey) setSelectedTestKey("");
      return;
    }
    if (selectedTestKey !== selectedTestOption.key) {
      setSelectedTestKey(selectedTestOption.key);
    }
  }, [
    chainsQuery.isLoading,
    chainsQuery.data,
    awaitingHistorical,
    selectedTestOption,
    selectedTestKey,
  ]);

  const effectiveEquipmentId = selectedTestOption?.equipment_id ?? equipmentId;
  const effectiveTestId = selectedTestOption?.test_id ?? "";
  const effectiveMethodName = selectedTestOption?.method_name ?? null;

  const chainsForTest = React.useMemo(
    () =>
      modeChains.filter(
        (c) =>
          c.equipment_id === effectiveEquipmentId &&
          c.test_id === effectiveTestId &&
          (c.method_name ?? null) === effectiveMethodName,
      ),
    [modeChains, effectiveEquipmentId, effectiveTestId, effectiveMethodName],
  );

  // Tầng 3: Mức QC khả dụng (1..3)
  const availableLevels = React.useMemo<LevelNumber[]>(() => {
    const set = new Set<LevelNumber>();
    for (const c of chainsForTest) set.add(c.level_no);
    return Array.from(set).sort((a, b) => a - b);
  }, [chainsForTest]);

  // Đồng bộ selectedLevels hợp lệ khi đổi Xét nghiệm / Chế độ
  React.useEffect(() => {
    if (availableLevels.length === 0 || awaitingHistorical) return;
    setSelectedLevels((prev) => {
      const valid = prev.filter((l) => availableLevels.includes(l));
      if (valid.length > 0) {
        return valid.length === prev.length ? prev : valid;
      }
      const levelWithTarget = availableLevels.find((lvl) =>
        chainsForTest.some((c) => c.level_no === lvl && Boolean(c.target)),
      );
      return [levelWithTarget ?? availableLevels[0]];
    });
  }, [
    availableLevels,
    chainsForTest,
    awaitingHistorical,
  ]);

  const effectiveSelectedLevels = React.useMemo<LevelNumber[]>(() => {
    const valid = selectedLevels.filter((l) => availableLevels.includes(l));
    if (valid.length > 0) return valid;
    return availableLevels.length > 0 ? [availableLevels[0]] : [];
  }, [selectedLevels, availableLevels]);

  // Chuỗi khả dụng theo Máy + Xét nghiệm + các Mức đang chọn
  const chainsForSelectedLevels = React.useMemo(
    () =>
      chainsForTest.filter((c) =>
        effectiveSelectedLevels.includes(c.level_no),
      ),
    [chainsForTest, effectiveSelectedLevels],
  );

  // Danh sách Lô QC khả dụng (gom theo qc_lot_id để tránh trùng khi 1 lô dùng chung nhiều mức)
  const availableLots = React.useMemo(() => {
    const map = new Map<
      string,
      {
        qc_lot_id: string;
        lot_number: string;
        levels: LevelNumber[];
        isActiveOnDay: boolean;
        chains: IqcOperationalChainDto[];
      }
    >();
    for (const c of chainsForSelectedLevels) {
      const existing = map.get(c.qc_lot_id);
      if (existing) {
        if (!existing.levels.includes(c.level_no)) {
          existing.levels.push(c.level_no);
          existing.levels.sort((a, b) => a - b);
        }
        existing.isActiveOnDay =
          existing.isActiveOnDay || (c.is_active_on_day ?? true);
        existing.chains.push(c);
      } else {
        map.set(c.qc_lot_id, {
          qc_lot_id: c.qc_lot_id,
          lot_number: c.lot_number,
          levels: [c.level_no],
          isActiveOnDay: c.is_active_on_day ?? true,
          chains: [c],
        });
      }
    }
    return Array.from(map.values()).sort((a, b) => {
      if (a.isActiveOnDay !== b.isActiveOnDay) return a.isActiveOnDay ? -1 : 1;
      const lvlDiff = a.levels[0] - b.levels[0];
      if (lvlDiff !== 0) return lvlDiff;
      return a.lot_number.localeCompare(b.lot_number, "vi");
    });
  }, [chainsForSelectedLevels]);

  // Đồng bộ selectedLotIds hợp lệ khi tập Lô khả dụng thay đổi
  React.useEffect(() => {
    if (availableLots.length === 0 || awaitingHistorical) return;
    const validSet = new Set(availableLots.map((l) => l.qc_lot_id));
    setSelectedLotIds((prev) => {
      if (allLotsPreferred) {
        const all = availableLots.map((l) => l.qc_lot_id);
        return prev.length === all.length && prev.every((id, i) => id === all[i])
          ? prev
          : all;
      }
      const filtered = prev.filter((id) => validSet.has(id));
      if (filtered.length > 0) {
        return filtered.length === prev.length ? prev : filtered;
      }
      return availableLots.map((l) => l.qc_lot_id);
    });
  }, [availableLots, allLotsPreferred, awaitingHistorical]);

  const effectiveSelectedLotIds = React.useMemo(() => {
    const validSet = new Set(availableLots.map((l) => l.qc_lot_id));
    const filtered = selectedLotIds.filter((id) => validSet.has(id));
    if (filtered.length > 0) return filtered;
    return availableLots.map((l) => l.qc_lot_id);
  }, [selectedLotIds, availableLots]);

  const activeChartChains = React.useMemo(() => {
    if (chainsForSelectedLevels.length === 0 || awaitingHistorical) return [];
    const lotSet = new Set(effectiveSelectedLotIds);
    return chainsForSelectedLevels
      .filter((c) => lotSet.has(c.qc_lot_id))
      .sort((a, b) => {
        if (a.level_no !== b.level_no) return a.level_no - b.level_no;
        return a.lot_number.localeCompare(b.lot_number, "vi");
      });
  }, [chainsForSelectedLevels, effectiveSelectedLotIds, awaitingHistorical]);

  // Thao tác chọn/bỏ từng Mức QC (tự thêm lô hoạt động của mức mới để hiển thị ngay trong 1 chạm)
  const toggleLevel = (lvl: LevelNumber) => {
    if (!availableLevels.includes(lvl)) return;
    const isSelected = effectiveSelectedLevels.includes(lvl);
    if (isSelected) {
      if (effectiveSelectedLevels.length <= 1) {
        setStatusAnnouncement("Cần giữ tối thiểu 1 mức QC trên biểu đồ.");
        return;
      }
      const nextLevels = effectiveSelectedLevels.filter((l) => l !== lvl);
      const remainingLotIds = new Set(
        chainsForTest
          .filter((c) => nextLevels.includes(c.level_no))
          .map((c) => c.qc_lot_id),
      );
      setSelectedLevels(nextLevels);
      setSelectedLotIds((prev) => prev.filter((id) => remainingLotIds.has(id)));
      setStatusAnnouncement(`Đã bỏ Mức ${lvl} khỏi biểu đồ.`);
      return;
    }

    const nextLevels = [...effectiveSelectedLevels, lvl].sort((a, b) => a - b);
    setSelectedLevels(nextLevels);

    const chainsOfNewLevel = chainsForTest.filter((c) => c.level_no === lvl);
    setSelectedLotIds((prev) => {
      const nextSet = new Set(prev);
      const alreadyCovered = chainsOfNewLevel.some((c) =>
        nextSet.has(c.qc_lot_id),
      );
      if (allLotsPreferred) {
        for (const c of chainsOfNewLevel) nextSet.add(c.qc_lot_id);
      } else if (!alreadyCovered) {
        const activeInLevel = chainsOfNewLevel.filter(
          (c) => c.is_active_on_day ?? true,
        );
        const toAdd =
          activeInLevel.length > 0 ? activeInLevel : chainsOfNewLevel.slice(0, 1);
        for (const c of toAdd) nextSet.add(c.qc_lot_id);
      }
      return Array.from(nextSet);
    });
    setStatusAnnouncement(`Đã thêm Mức ${lvl} vào biểu đồ.`);
  };

  const selectAllLevels = () => {
    if (availableLevels.length === 0) return;
    setSelectedLevels([...availableLevels]);
    setSelectedLotIds((prev) => {
      const nextSet = new Set(prev);
      for (const lvl of availableLevels) {
        const lvlChains = chainsForTest.filter((c) => c.level_no === lvl);
        if (allLotsPreferred) {
          for (const c of lvlChains) nextSet.add(c.qc_lot_id);
        } else if (!lvlChains.some((c) => nextSet.has(c.qc_lot_id))) {
          const activeInLevel = lvlChains.filter(
            (c) => c.is_active_on_day ?? true,
          );
          const toAdd =
            activeInLevel.length > 0 ? activeInLevel : lvlChains.slice(0, 1);
          for (const c of toAdd) nextSet.add(c.qc_lot_id);
        }
      }
      return Array.from(nextSet);
    });
    setStatusAnnouncement(
      `Đã gộp tất cả ${availableLevels.length} mức QC trên cùng biểu đồ.`,
    );
  };

  const toggleLot = (lotId: string) => {
    const isSelected = effectiveSelectedLotIds.includes(lotId);
    if (isSelected) {
      if (effectiveSelectedLotIds.length <= 1) {
        setStatusAnnouncement("Cần giữ tối thiểu 1 lô QC trên biểu đồ.");
        return;
      }
      const nextLots = effectiveSelectedLotIds.filter((id) => id !== lotId);
      const nextLotSet = new Set(nextLots);
      const coveredLevels = effectiveSelectedLevels.filter((lvl) =>
        chainsForTest.some(
          (c) => c.level_no === lvl && nextLotSet.has(c.qc_lot_id),
        ),
      );
      setAllLotsPreferred(false);
      setSelectedLotIds(nextLots);
      if (
        coveredLevels.length > 0 &&
        coveredLevels.length < effectiveSelectedLevels.length
      ) {
        setSelectedLevels(coveredLevels);
      }
    } else {
      const next = [...effectiveSelectedLotIds, lotId];
      setSelectedLotIds(next);
      setAllLotsPreferred(next.length === availableLots.length);
    }
  };

  const selectAllLots = () => {
    const allIds = availableLots.map((l) => l.qc_lot_id);
    setSelectedLotIds(allIds);
    setAllLotsPreferred(true);
    setStatusAnnouncement(`Đã chọn tất cả ${allIds.length} lô QC.`);
  };

  // Tách chữ ký chuỗi (reset chế độ trục Y & legend) và chữ ký ngày (chỉ reset phân trang cursor)
  const activeChainIds = React.useMemo(
    () => activeChartChains.map((c) => c.id),
    [activeChartChains],
  );
  const chainSignature = activeChainIds.join(",");
  const selectionSignature = `${chainSignature}::${fromDate}::${toDate}`;
  const selectionSignatureRef = React.useRef(selectionSignature);
  selectionSignatureRef.current = selectionSignature;

  React.useEffect(() => {
    setUserChoseLjScale(false);
    setUserChoseStepScale(false);
    setHiddenSeries(new Set());
  }, [chainSignature]);

  React.useEffect(() => {
    loadMoreGenRef.current += 1;
    setExtraPagesByChain({});
    setLoadMoreError(null);
    loadingMoreRef.current = false;
    setLoadingMore(false);
  }, [selectionSignature]);

  // 1 LẦN GỌI (tự chia lô <= 24 chuỗi nếu vượt giới hạn API) lấy đủ dữ liệu đa Mức & đa Lô
  const chartSeriesQuery = useQuery({
    queryKey: ["mod003-iqc", "chart", "series", activeChainIds, fromDate, toDate, 1000],
    queryFn: async () => {
      if (activeChainIds.length <= MAX_CHART_CHAIN_BATCH) {
        return apiClient.getIqcChartSeries({
          chain_ids: activeChainIds,
          from: fromDate,
          to: toDate,
          limit: 1000,
        });
      }
      const chunks: string[][] = [];
      for (let i = 0; i < activeChainIds.length; i += MAX_CHART_CHAIN_BATCH) {
        chunks.push(activeChainIds.slice(i, i + MAX_CHART_CHAIN_BATCH));
      }
      const responses = await Promise.all(
        chunks.map((chunk) =>
          apiClient.getIqcChartSeries({
            chain_ids: chunk,
            from: fromDate,
            to: toDate,
            limit: 1000,
          }),
        ),
      );
      const mergedSeries = responses.flatMap((r) => r.series ?? []);
      return {
        ...responses[0],
        series: mergedSeries,
      };
    },
    enabled:
      activeChainIds.length > 0 &&
      !dateRangeInvalid &&
      Boolean(fromDate && toDate),
  });

  const chartLoading = awaitingHistorical || chartSeriesQuery.isLoading;
  const chartError =
    chartSeriesQuery.error ??
    (activeChainIds.length === 0 ? historicalChain.error : null) ??
    null;

  // Dựng danh sách chuỗi vẽ biểu đồ (kèm màu theo Mức + hình/nét theo Lô)
  const {
    seriesList,
    allPlottedPoints,
    latestTarget,
    allTargets,
    hasNextPage,
    lotStyleByLotId,
  } = React.useMemo(() => {
    const respSeries = chartSeriesQuery.data?.series ?? [];
    const respByChainId = new Map<string, IqcChartSeriesDto>();
    for (const s of respSeries) respByChainId.set(s.chain_id, s);

    const earliestTsByChain = new Map<string, number>();
    for (const chain of activeChartChains) {
      const resp = respByChainId.get(chain.id);
      const firstPt = resp?.points[0];
      if (firstPt) {
        earliestTsByChain.set(chain.id, Date.parse(firstPt.measured_at));
      }
    }

    const nameMap = buildSeriesNames(activeChartChains);
    const lotStyles = assignLotVisualStyles(activeChartChains, earliestTsByChain);

    const builtSeries: ChartSeriesInput[] = [];
    const flatPoints: PlottedIqcPoint[] = [];
    const collectedTargets: IqcTargetDto[] = [];
    const seenTargetIds = new Set<string>();
    let anyCursor = false;

    for (const chain of activeChartChains) {
      const resp = respByChainId.get(chain.id);
      const extra = extraPagesByChain[chain.id];
      const seriesName = nameMap.get(chain.id) ?? `Mức ${chain.level_no} · ${chain.lot_number}`;
      const levelStyle = LEVEL_STYLES[chain.level_no];
      const lotStyle = lotStyles.get(chain.qc_lot_id) ?? {
        rank: 0,
        symbol: "circle",
        lineType: "solid",
        shapeLabel: "Tròn · nét liền",
        shortLineLabel: "Nét liền",
      };

      const targetById = new Map<string, IqcTargetDto>();
      const chainTargets: IqcTargetDto[] = [];
      const seenChainTargets = new Set<string>();

      for (const t of [...(resp?.targets ?? []), ...(extra?.targets ?? [])]) {
        targetById.set(t.id, t);
        if (!seenChainTargets.has(t.id)) {
          seenChainTargets.add(t.id);
          chainTargets.push(t);
        }
        if (!seenTargetIds.has(t.id)) {
          seenTargetIds.add(t.id);
          collectedTargets.push(t);
        }
      }
      if (chain.target && !seenChainTargets.has(chain.target.id)) {
        seenChainTargets.add(chain.target.id);
        chainTargets.push(chain.target);
        targetById.set(chain.target.id, chain.target);
        if (!seenTargetIds.has(chain.target.id)) {
          seenTargetIds.add(chain.target.id);
          collectedTargets.push(chain.target);
        }
      }
      chainTargets.sort((a, b) => {
        const cmp = a.effective_from.localeCompare(b.effective_from);
        if (cmp !== 0) return cmp;
        const aCurrent = a.id === chain.target?.id ? 1 : 0;
        const bCurrent = b.id === chain.target?.id ? 1 : 0;
        if (aCurrent !== bCurrent) return aCurrent - bCurrent;
        const aOpen = !a.effective_to || a.effective_to >= toDate ? 1 : 0;
        const bOpen = !b.effective_to || b.effective_to >= toDate ? 1 : 0;
        return aOpen - bOpen;
      });

      const seenPointIds = new Set<string>();
      const chainPoints: PlottedIqcPoint[] = [];
      for (const pt of [...(resp?.points ?? []), ...(extra?.points ?? [])]) {
        if (seenPointIds.has(pt.id)) continue;
        seenPointIds.add(pt.id);
        const plotted: PlottedIqcPoint = {
          point: pt,
          target: targetById.get(pt.control_limit_id) ?? chain.target ?? null,
          lotNumber: chain.lot_number,
          qcLotId: chain.qc_lot_id,
          chainId: chain.id,
          levelNo: chain.level_no,
          seriesName,
          resetOnLotChange: resp?.reset_on_lot_change ?? chain.reset_on_lot_change,
        };
        chainPoints.push(plotted);
        flatPoints.push(plotted);
      }

      chainPoints.sort((a, b) => {
        const diff =
          Date.parse(a.point.measured_at) - Date.parse(b.point.measured_at);
        if (diff !== 0) return diff;
        return a.point.id.localeCompare(b.point.id);
      });

      const currentCursor = extra ? extra.nextCursor : (resp?.next_cursor ?? null);
      if (currentCursor) anyCursor = true;

      builtSeries.push({
        chain,
        seriesName,
        levelStyle,
        lotStyle,
        targets: chainTargets,
        points: chainPoints,
      });
    }

    flatPoints.sort((a, b) => {
      const diff =
        Date.parse(a.point.measured_at) - Date.parse(b.point.measured_at);
      if (diff !== 0) return diff;
      if (a.levelNo !== b.levelNo) return a.levelNo - b.levelNo;
      return a.point.id.localeCompare(b.point.id);
    });

    collectedTargets.sort((a, b) =>
      a.effective_from.localeCompare(b.effective_from),
    );
    const fallback =
      activeChartChains[activeChartChains.length - 1]?.target ??
      collectedTargets[collectedTargets.length - 1] ??
      flatPoints[flatPoints.length - 1]?.target ??
      null;

    return {
      seriesList: builtSeries,
      allPlottedPoints: flatPoints,
      latestTarget: fallback,
      allTargets: collectedTargets,
      hasNextPage: anyCursor,
      lotStyleByLotId: lotStyles,
    };
  }, [activeChartChains, chartSeriesQuery.data, extraPagesByChain]);

  // Các chuỗi & điểm đang hiển thị (đồng bộ trực tiếp với Legend bật/tắt trên đồ thị)
  const visibleSeriesList = React.useMemo(
    () => seriesList.filter((s) => !hiddenSeries.has(s.seriesName)),
    [seriesList, hiddenSeries],
  );
  const visiblePoints = React.useMemo(
    () => allPlottedPoints.filter((p) => !hiddenSeries.has(p.seriesName)),
    [allPlottedPoints, hiddenSeries],
  );

  const activeLevels = React.useMemo<LevelNumber[]>(() => {
    const set = new Set<LevelNumber>();
    for (const c of activeChartChains) set.add(c.level_no);
    return Array.from(set).sort((a, b) => a - b);
  }, [activeChartChains]);

  const distinctLevelCount = activeLevels.length;
  const distinctLotCount = React.useMemo(
    () => new Set(activeChartChains.map((c) => c.qc_lot_id)).size,
    [activeChartChains],
  );
  const isMultiLevel = distinctLevelCount >= 2;

  // Quy tắc mặc định trục Y Levey-Jennings:
  // - >=2 mức: bắt buộc Z-score (SDI), khóa tạm Giá trị thực
  // - 1 mức + >=2 lô (hoặc nhiều mốc Mean/SD): mặc định Z-score (SDI), cho phép chuyển sang Giá trị thực
  // - 1 mức + 1 lô + 1 mốc: mặc định Giá trị thực
  React.useEffect(() => {
    if (chartMode !== "lj") return;
    if (isMultiLevel) {
      setLjScale("sdi");
      return;
    }
    if (userChoseLjScale) return;
    if (distinctLotCount >= 2) {
      setLjScale("sdi");
      return;
    }
    const distinctTargets = new Set<string>();
    for (const p of allPlottedPoints) {
      if (p.target?.target_mean != null && p.target?.target_sd != null) {
        distinctTargets.add(`${p.target.target_mean}:${p.target.target_sd}`);
      }
    }
    setLjScale(distinctTargets.size > 1 ? "sdi" : "value");
  }, [chartMode, isMultiLevel, distinctLotCount, allPlottedPoints, userChoseLjScale]);

  const effectiveLjScale: "value" | "sdi" = isMultiLevel ? "sdi" : ljScale;

  const lotOverlapDisparity = React.useMemo(
    () =>
      chartMode === "lj" && effectiveLjScale === "value" && !isMultiLevel
        ? detectOverlappingLotDisparity(visibleSeriesList)
        : { hasDisparity: false, detail: null },
    [chartMode, effectiveLjScale, isMultiLevel, visibleSeriesList],
  );

  // Tương thích & quy tắc mặc định Step Chart (Thang bậc gốc vs Độ lệch Δ bậc)
  const stepCompatibility = React.useMemo(
    () => analyzeStepCompatibility(seriesList),
    [seriesList],
  );

  React.useEffect(() => {
    if (chartMode !== "step") return;
    if (!stepCompatibility.canUseRawScale) {
      setStepScale("delta");
      return;
    }
    if (userChoseStepScale) return;
    setStepScale(stepCompatibility.hasDifferentExpected ? "delta" : "raw");
  }, [
    chartMode,
    stepCompatibility.canUseRawScale,
    stepCompatibility.hasDifferentExpected,
    userChoseStepScale,
  ]);

  const effectiveStepScale: "raw" | "delta" =
    stepCompatibility.canUseRawScale ? stepScale : "delta";

  const batchCapaMap = React.useMemo(() => {
    const map = findBatchCapaFromPoints(allPlottedPoints.map((p) => p.point));
    for (const [b, info] of Object.entries(sessionCapaByBatch)) {
      map.set(b, info);
    }
    return map;
  }, [allPlottedPoints, sessionCapaByBatch]);

  // Nạp trang cursor tiếp theo cho từng chuỗi còn next_cursor (chống race Reload & chuyển A->B->A bằng loadMoreGenRef)
  const handleLoadMore = async () => {
    if (loadingMoreRef.current || loadingMore) return;
    const reqSig = selectionSignatureRef.current;
    const reqGen = ++loadMoreGenRef.current;
    loadingMoreRef.current = true;
    setLoadingMore(true);
    setLoadMoreError(null);
    try {
      const respByChainId = new Map<string, IqcChartSeriesDto>();
      for (const s of chartSeriesQuery.data?.series ?? []) {
        respByChainId.set(s.chain_id, s);
      }

      const updates: Record<
        string,
        {
          points: IqcChartPointDto[];
          targets: IqcTargetDto[];
          nextCursor: IqcChartCursorDto | null;
        }
      > = {};
      await Promise.all(
        activeChartChains.map(async (chain) => {
          const base = respByChainId.get(chain.id);
          const prevExtra = extraPagesByChain[chain.id];
          const cursor = prevExtra
            ? prevExtra.nextCursor
            : (base?.next_cursor ?? null);
          if (!cursor) return;
          const next = await apiClient.getIqcChart({
            chain_id: chain.id,
            level_no: chain.level_no,
            from: fromDate,
            to: toDate,
            after_at: cursor.after_at,
            after_id: cursor.after_id,
            limit: 1000,
          });
          updates[chain.id] = {
            points: [...(prevExtra?.points ?? []), ...next.points],
            targets: [...(prevExtra?.targets ?? []), ...next.targets],
            nextCursor: next.next_cursor,
          };
        }),
      );
      if (
        selectionSignatureRef.current !== reqSig ||
        loadMoreGenRef.current !== reqGen
      ) {
        return;
      }
      setExtraPagesByChain((prev) => ({ ...prev, ...updates }));
    } catch (err) {
      if (
        selectionSignatureRef.current !== reqSig ||
        loadMoreGenRef.current !== reqGen
      ) {
        return;
      }
      setLoadMoreError(
        err instanceof ApiError
          ? err.detail
          : "Không thể tải thêm điểm dữ liệu lịch sử.",
      );
    } finally {
      if (
        selectionSignatureRef.current === reqSig &&
        loadMoreGenRef.current === reqGen
      ) {
        loadingMoreRef.current = false;
        setLoadingMore(false);
      }
    }
  };

  // Thống kê tổng hợp trên các chuỗi đang hiển thị
  const stats = React.useMemo(() => {
    let pass = 0;
    let warn = 0;
    let reject = 0;
    let excluded = 0;
    let validTotal = 0;
    let validPass = 0;
    for (const item of visiblePoints) {
      const st = normalizeRunStatus(item.point.status);
      if (item.point.is_excluded) {
        excluded += 1;
      } else {
        validTotal += 1;
        if (st === "PASS") validPass += 1;
      }
      if (st === "PASS") pass += 1;
      else if (st === "WARNING") warn += 1;
      else if (st === "REJECT") reject += 1;
    }
    const total = visiblePoints.length;
    const passPct =
      validTotal > 0 ? Math.round((validPass / validTotal) * 1000) / 10 : null;
    return { total, validTotal, pass, warn, reject, excluded, passPct };
  }, [visiblePoints]);

  // Bảng tóm tắt thống kê từng nhóm (Mức QC · Lô QC) đang hiển thị
  const summaryStatsRows = React.useMemo(
    () => computeSeriesSummaryStats(visibleSeriesList),
    [visibleSeriesList],
  );

  // Ưu tiên chuỗi đang hoạt động có dữ liệu/mục tiêu mới nhất thay vì lô lịch sử đứng cuối bảng chữ cái
  const primaryChain = React.useMemo(() => {
    if (activeChartChains.length === 0) return null;
    const activeOnes = activeChartChains.filter(
      (c) => c.is_active_on_day ?? true,
    );
    const pool = activeOnes.length > 0 ? activeOnes : activeChartChains;
    return pool[0] ?? activeChartChains[0];
  }, [activeChartChains]);
  const anomalyRows = React.useMemo(
    () =>
      [...visiblePoints]
        .filter(
          (item) =>
            item.point.violations.length > 0 ||
            item.point.is_excluded ||
            Boolean(item.point.corrective_note),
        )
        .reverse(),
    [visiblePoints],
  );

  const openPointDrawer = (item: PlottedIqcPoint) => {
    const ch =
      activeChartChains.find((c) => c.id === item.chainId) ?? primaryChain;
    if (!ch) return;
    setSelectedPointCtx({
      point: item.point,
      target: item.target,
      equipmentName: ch.equipment_name,
      testCode: ch.test_code,
      testName: ch.test_name,
      dataType: ch.data_type,
      unit: ch.unit,
      lotNumber: item.lotNumber,
      batchCapa: batchCapaMap.get(item.point.batch_id) ?? null,
    });
  };

  const applyDatePreset = (days: number) => {
    setToDate(todayVn);
    setFromDate(shiftIsoDate(todayVn, -(days - 1)));
  };

  const showAnomalyCapaCol =
    !isViewer ||
    anomalyRows.some(
      (item) =>
        Boolean(findLinkedCapa(item.point.violations)) ||
        batchCapaMap.has(item.point.batch_id),
    );

  const allLevelsSelected =
    availableLevels.length > 0 &&
    availableLevels.every((lvl) => effectiveSelectedLevels.includes(lvl));
  const allLotsSelected =
    availableLots.length > 0 &&
    availableLots.every((lot) => effectiveSelectedLotIds.includes(lot.qc_lot_id));

  // Dữ liệu chú giải hình dạng/kiểu nét cho các Lô đang hiển thị
  const legendLotStyleGuide = React.useMemo(() => {
    const seen = new Map<number, { style: LotVisualStyle; lots: string[] }>();
    for (const s of seriesList) {
      const entry = seen.get(s.lotStyle.rank);
      if (entry) {
        if (!entry.lots.includes(s.chain.lot_number)) {
          entry.lots.push(s.chain.lot_number);
        }
      } else {
        seen.set(s.lotStyle.rank, {
          style: s.lotStyle,
          lots: [s.chain.lot_number],
        });
      }
    }
    return Array.from(seen.values()).sort((a, b) => a.style.rank - b.style.rank);
  }, [seriesList]);

  const usePopoverLotPicker = availableLots.length > 6;

  return (
    <div className="min-w-0 space-y-4">
      <p role="status" aria-live="polite" className="sr-only">
        {statusAnnouncement}
      </p>

      {/* Thanh điều khiển chế độ biểu đồ & bộ lọc đa Mức + đa Lô */}
      <Card className="min-w-0">
        <CardContent className="space-y-3 p-3 sm:p-4">
          <search aria-label="Bộ lọc biểu đồ nội kiểm" className="block space-y-3">
            {/* Hàng 1: Chuyển đổi Levey-Jennings ↔ Step Chart + Công tắc trục Y + Chọn nhanh ngày */}
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3">
              <div
                role="group"
                aria-label="Chế độ biểu đồ nội kiểm"
                className="inline-flex max-w-full overflow-x-auto rounded-md border border-border bg-background p-0.5"
              >
                <button
                  type="button"
                  aria-pressed={chartMode === "lj"}
                  onClick={() => setChartMode("lj")}
                  data-testid="iqc-mode-lj-btn"
                  className={cn(
                    "inline-flex min-h-9 shrink-0 items-center gap-1.5 rounded px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                    chartMode === "lj"
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  <Activity className="size-3.5" aria-hidden="true" />
                  Levey-Jennings ({quantCount})
                </button>
                <button
                  type="button"
                  aria-pressed={chartMode === "step"}
                  onClick={() => setChartMode("step")}
                  data-testid="iqc-mode-step-btn"
                  className={cn(
                    "inline-flex min-h-9 shrink-0 items-center gap-1.5 rounded px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                    chartMode === "step"
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  <GitCommitHorizontal className="size-3.5" aria-hidden="true" />
                  Step Chart ({stepCount})
                </button>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {chartMode === "lj" ? (
                  <div
                    role="group"
                    aria-label="Chế độ trục tung Levey-Jennings"
                    className="inline-flex max-w-full overflow-x-auto rounded-md border border-border bg-background p-0.5"
                  >
                    <button
                      type="button"
                      aria-pressed={effectiveLjScale === "sdi"}
                      onClick={() => {
                        setUserChoseLjScale(true);
                        setLjScale("sdi");
                        setStatusAnnouncement("Đã chuyển trục tung sang Chuẩn hóa Z-score (SDI).");
                      }}
                      data-testid="iqc-lj-scale-sdi"
                      className={cn(
                        "min-h-9 rounded px-2.5 py-1 text-xs font-medium whitespace-nowrap transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                        effectiveLjScale === "sdi"
                          ? "bg-card text-foreground shadow-sm"
                          : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      Chuẩn hóa Z-score (SDI)
                    </button>
                    <button
                      type="button"
                      aria-pressed={effectiveLjScale === "value"}
                      aria-disabled={isMultiLevel || undefined}
                      aria-describedby={isMultiLevel ? "iqc-lj-scale-note" : undefined}
                      onClick={() => {
                        if (isMultiLevel) return;
                        setUserChoseLjScale(true);
                        setLjScale("value");
                        setStatusAnnouncement("Đã chuyển trục tung sang Giá trị thực.");
                      }}
                      data-testid="iqc-lj-scale-value"
                      className={cn(
                        "min-h-9 rounded px-2.5 py-1 text-xs font-medium whitespace-nowrap transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                        isMultiLevel
                          ? "cursor-not-allowed text-muted-foreground/50"
                          : effectiveLjScale === "value"
                            ? "bg-card text-foreground shadow-sm"
                            : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      Giá trị thực
                    </button>
                  </div>
                ) : (
                  <div className="flex flex-wrap items-center gap-2">
                    <div
                      role="group"
                      aria-label="Chế độ trục tung Step Chart"
                      className="inline-flex max-w-full overflow-x-auto rounded-md border border-border bg-background p-0.5"
                    >
                      <button
                        type="button"
                        aria-pressed={effectiveStepScale === "raw"}
                        aria-disabled={!stepCompatibility.canUseRawScale || undefined}
                        aria-describedby={
                          !stepCompatibility.canUseRawScale
                            ? "iqc-step-scale-note"
                            : undefined
                        }
                        onClick={() => {
                          if (!stepCompatibility.canUseRawScale) return;
                          setUserChoseStepScale(true);
                          setStepScale("raw");
                          setStatusAnnouncement("Đã chuyển Step Chart sang Thang bậc gốc.");
                        }}
                        data-testid="iqc-step-scale-raw"
                        className={cn(
                          "min-h-9 rounded px-2.5 py-1 text-xs font-medium whitespace-nowrap transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                          !stepCompatibility.canUseRawScale
                            ? "cursor-not-allowed text-muted-foreground/50"
                            : effectiveStepScale === "raw"
                              ? "bg-card text-foreground shadow-sm"
                              : "text-muted-foreground hover:text-foreground",
                        )}
                      >
                        Thang bậc gốc
                      </button>
                      <button
                        type="button"
                        aria-pressed={effectiveStepScale === "delta"}
                        onClick={() => {
                          setUserChoseStepScale(true);
                          setStepScale("delta");
                          setStatusAnnouncement("Đã chuyển Step Chart sang Độ lệch Δ bậc so với đích.");
                        }}
                        data-testid="iqc-step-scale-delta"
                        className={cn(
                          "min-h-9 rounded px-2.5 py-1 text-xs font-medium whitespace-nowrap transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                          effectiveStepScale === "delta"
                            ? "bg-card text-foreground shadow-sm"
                            : "text-muted-foreground hover:text-foreground",
                        )}
                      >
                        Độ lệch Δ bậc
                      </button>
                    </div>
                    {primaryChain && canManageIqc && !isViewer ? (
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        onClick={() => setStepTargetOpen(true)}
                        title={`Thiết lập mốc bậc cho Mức ${primaryChain.level_no} · Lô ${primaryChain.lot_number}`}
                        className="min-h-9 text-xs sm:min-h-8 [@media(pointer:coarse)]:min-h-11"
                      >
                        <SlidersHorizontal className="size-3.5" aria-hidden="true" />
                        <span>
                          Thiết lập mốc bậc
                          {activeChartChains.length > 1
                            ? ` (L${primaryChain.level_no})`
                            : ""}
                        </span>
                      </Button>
                    ) : null}
                  </div>
                )}

                <div
                  role="group"
                  aria-label="Chọn nhanh khoảng ngày biểu đồ"
                  className="inline-flex rounded-md border border-border bg-background p-0.5"
                >
                  {([7, 30, 90] as const).map((days) => {
                    const isActivePreset =
                      toDate === todayVn &&
                      fromDate === shiftIsoDate(todayVn, -(days - 1));
                    return (
                      <button
                        key={days}
                        type="button"
                        aria-label={`Xem ${days} ngày gần nhất`}
                        aria-pressed={isActivePreset}
                        onClick={() => applyDatePreset(days)}
                        className={cn(
                          "min-h-9 min-w-9 rounded px-2 py-1 text-xs font-medium transition-colors sm:min-h-8 sm:min-w-8 sm:text-[11px] [@media(pointer:coarse)]:min-h-11 [@media(pointer:coarse)]:min-w-11",
                          isActivePreset
                            ? "bg-card text-foreground shadow-sm"
                            : "text-muted-foreground hover:bg-card hover:text-foreground",
                        )}
                      >
                        {days}N
                      </button>
                    );
                  })}
                </div>
              </div>
            </div>

            {/* Chú thích gọn khi khóa tạm Giá trị thực (gộp >=2 mức) hoặc khóa Thang bậc gốc */}
            {chartMode === "lj" && isMultiLevel ? (
              <p
                id="iqc-lj-scale-note"
                className="flex items-start gap-1.5 rounded-md border border-primary/20 bg-primary/5 px-2.5 py-1.5 text-xs text-primary"
              >
                <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                <span>
                  Đang gộp <strong>{distinctLevelCount} mức QC</strong> có Mean/SD khác
                  nhau — tự động dùng <strong>Z-score (SDI)</strong> (tạm khóa chế độ Giá
                  trị thực).
                </span>
              </p>
            ) : null}

            {chartMode === "step" && !stepCompatibility.canUseRawScale ? (
              <p
                id="iqc-step-scale-note"
                className="flex items-start gap-1.5 rounded-md border border-primary/20 bg-primary/5 px-2.5 py-1.5 text-xs text-primary"
              >
                <Info className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                <span>
                  Các chuỗi đang chọn có thang bậc khác nhau — tự động quy về{" "}
                  <strong>Độ lệch Δ bậc</strong> (đích = 0 bậc).
                </span>
              </p>
            ) : null}

            {/* Hàng 2: Bộ lọc Máy xét nghiệm · Xét nghiệm · Khoảng ngày */}
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-12">
              <div className="min-w-0 space-y-1 lg:col-span-3">
                <Label htmlFor="iqc-chart-equipment">Máy xét nghiệm</Label>
                <Select
                  id="iqc-chart-equipment"
                  value={equipmentId}
                  onChange={(e) => setEquipmentId(e.target.value)}
                  disabled={equipmentOptions.length === 0}
                  className="h-auto min-h-9 text-base sm:text-xs [@media(pointer:coarse)]:min-h-11"
                >
                  <option value="">Tất cả máy ({equipmentOptions.length})</option>
                  {equipmentOptions.map((eq) => (
                    <option key={eq.id} value={eq.id}>
                      {eq.name}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="min-w-0 space-y-1 lg:col-span-5">
                <Label htmlFor="iqc-chart-test">Xét nghiệm</Label>
                <Select
                  id="iqc-chart-test"
                  value={selectedTestOption?.key ?? ""}
                  onChange={(e) => setSelectedTestKey(e.target.value)}
                  disabled={testOptions.length === 0}
                  className="h-auto min-h-9 text-base sm:text-xs [@media(pointer:coarse)]:min-h-11"
                >
                  {testOptions.length === 0 ? (
                    <option value="">Không có xét nghiệm</option>
                  ) : (
                    testOptions.map((t) => (
                      <option key={t.key} value={t.key}>
                        {t.code} — {t.name}
                        {t.method_name ? ` · ${t.method_name}` : ""}
                        {!equipmentId ? ` (${t.equipment_name})` : ""}
                      </option>
                    ))
                  )}
                </Select>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:col-span-2 sm:grid-cols-2 lg:col-span-4">
                <div className="min-w-0 space-y-1">
                  <Label htmlFor="iqc-chart-from">Từ ngày</Label>
                  <Input
                    id="iqc-chart-from"
                    type="date"
                    max={todayVn}
                    value={fromDate}
                    aria-invalid={dateRangeInvalid || undefined}
                    aria-describedby={
                      dateRangeInvalid ? "iqc-chart-date-error" : undefined
                    }
                    onChange={(e) => {
                      if (e.target.value) setFromDate(e.target.value);
                    }}
                    className="h-auto min-h-9 text-base tabular-nums sm:text-xs [@media(pointer:coarse)]:min-h-11"
                  />
                </div>
                <div className="min-w-0 space-y-1">
                  <Label htmlFor="iqc-chart-to">Đến ngày</Label>
                  <Input
                    id="iqc-chart-to"
                    type="date"
                    max={todayVn}
                    value={toDate}
                    aria-invalid={dateRangeInvalid || undefined}
                    aria-describedby={
                      dateRangeInvalid ? "iqc-chart-date-error" : undefined
                    }
                    onChange={(e) => {
                      if (e.target.value) setToDate(e.target.value);
                    }}
                    className="h-auto min-h-9 text-base tabular-nums sm:text-xs [@media(pointer:coarse)]:min-h-11"
                  />
                </div>
              </div>
            </div>

            {/* Hàng 3: Tầng con đa Mức QC & đa Lô QC (1 chạm gộp thêm ngay) */}
            {selectedTestOption ? (
              <div className="grid grid-cols-1 gap-3 border-t border-border pt-3 lg:grid-cols-12">
                {/* Chọn nhiều Mức QC */}
                <fieldset className="min-w-0 space-y-1.5 lg:col-span-5">
                  <legend className="text-xs font-medium text-foreground">
                    Mức QC{" "}
                    <span className="font-normal text-muted-foreground">
                      (chọn 1–3 mức)
                    </span>
                  </legend>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {ALL_LEVELS.map((lvl) => {
                      const enabled = availableLevels.includes(lvl);
                      const active =
                        enabled && effectiveSelectedLevels.includes(lvl);
                      const isOnlySelected =
                        active && effectiveSelectedLevels.length === 1;
                      const style = LEVEL_STYLES[lvl];
                      return (
                        <button
                          key={lvl}
                          type="button"
                          aria-pressed={active}
                          aria-disabled={isOnlySelected || undefined}
                          disabled={!enabled}
                          data-testid={`iqc-level-toggle-${lvl}`}
                          onClick={() => toggleLevel(lvl)}
                          className={cn(
                            "inline-flex min-h-9 items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-semibold tabular-nums transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                            "disabled:cursor-not-allowed disabled:opacity-40",
                            active
                              ? "border-transparent text-white shadow-sm"
                              : "border-border bg-card text-foreground hover:bg-muted",
                          )}
                          style={
                            active
                              ? { backgroundColor: style.stroke }
                              : undefined
                          }
                        >
                          <span
                            aria-hidden="true"
                            className="inline-block size-2.5 rounded-full border border-white/80"
                            style={{
                              backgroundColor: active ? "#ffffff" : style.stroke,
                            }}
                          />
                          <span>Mức {lvl}</span>
                        </button>
                      );
                    })}

                    {availableLevels.length > 1 ? (
                      <button
                        type="button"
                        aria-pressed={allLevelsSelected}
                        onClick={selectAllLevels}
                        data-testid="iqc-level-merge-all"
                        className={cn(
                          "inline-flex min-h-9 items-center gap-1 rounded-md border px-2.5 py-1 text-xs font-semibold transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                          allLevelsSelected
                            ? "border-primary bg-primary/10 text-primary"
                            : "border-dashed border-primary/50 bg-background text-primary hover:bg-primary/5",
                        )}
                      >
                        <Layers className="size-3.5" aria-hidden="true" />
                        Gộp tất cả mức
                      </button>
                    ) : null}
                  </div>
                </fieldset>

                {/* Chọn nhiều Lô QC (lọc theo Máy + Xét nghiệm + các Mức đang chọn) */}
                <fieldset className="min-w-0 space-y-1.5 lg:col-span-7">
                  <legend className="text-xs font-medium text-foreground">
                    Lô QC{" "}
                    <span className="font-normal text-muted-foreground tabular-nums">
                      ({effectiveSelectedLotIds.length}/{availableLots.length} lô)
                    </span>
                  </legend>

                  {availableLots.length === 0 ? (
                    <p className="text-xs text-muted-foreground">
                      Chưa có lô QC cho mức đang chọn.
                    </p>
                  ) : usePopoverLotPicker ? (
                    <div className="flex flex-wrap items-center gap-1.5">
                      <button
                        type="button"
                        popoverTarget={lotPopoverId}
                        style={{ anchorName: lotAnchorName } as React.CSSProperties}
                        data-testid="iqc-lot-popover-trigger"
                        className="inline-flex min-h-9 items-center gap-2 rounded-md border border-input bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:bg-muted sm:min-h-8 [@media(pointer:coarse)]:min-h-11"
                      >
                        <span>
                          Chọn lô QC ({effectiveSelectedLotIds.length}/
                          {availableLots.length})
                        </span>
                        <ChevronDown className="size-3.5" aria-hidden="true" />
                      </button>

                      <button
                        type="button"
                        aria-pressed={allLotsSelected}
                        onClick={selectAllLots}
                        data-testid="iqc-lot-select-all"
                        className={cn(
                          "inline-flex min-h-9 items-center gap-1 rounded-md border px-2.5 py-1 text-xs font-semibold transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                          allLotsSelected
                            ? "border-primary bg-primary/10 text-primary"
                            : "border-dashed border-primary/50 bg-background text-primary hover:bg-primary/5",
                        )}
                      >
                        Tất cả lô
                      </button>

                      <div
                        id={lotPopoverId}
                        popover="auto"
                        aria-label="Danh sách chọn lô QC"
                        style={
                          { positionAnchor: lotAnchorName } as React.CSSProperties
                        }
                        className="iqc-lot-popover w-72 p-2"
                      >
                        <div className="mb-1.5 flex items-center justify-between border-b border-border pb-1.5 text-xs font-semibold">
                          <span>Chọn nhiều lô QC</span>
                          <button
                            type="button"
                            onClick={selectAllLots}
                            className="inline-flex min-h-7 items-center rounded px-1.5 text-primary hover:underline [@media(pointer:coarse)]:min-h-11"
                          >
                            Chọn tất cả
                          </button>
                        </div>
                        <div className="space-y-1">
                          {availableLots.map((lot) => {
                            const checked = effectiveSelectedLotIds.includes(
                              lot.qc_lot_id,
                            );
                            const isOnlyLot =
                              checked && effectiveSelectedLotIds.length === 1;
                            const style = lotStyleByLotId.get(lot.qc_lot_id);
                            const primaryLvl = lot.levels[0];
                            return (
                              <label
                                key={lot.qc_lot_id}
                                className="flex min-h-9 cursor-pointer items-center gap-2 rounded px-2 py-1 text-xs hover:bg-muted [@media(pointer:coarse)]:min-h-11"
                              >
                                <input
                                  type="checkbox"
                                  checked={checked}
                                  aria-disabled={isOnlyLot || undefined}
                                  onChange={() => toggleLot(lot.qc_lot_id)}
                                  className="size-4 accent-primary"
                                />
                                {style ? (
                                  <LotShapeIcon
                                    symbol={style.symbol}
                                    color={LEVEL_STYLES[primaryLvl].stroke}
                                  />
                                ) : null}
                                <span className="font-mono font-medium">
                                  {lot.lot_number}
                                </span>
                                <span className="ml-auto text-[10px] text-muted-foreground">
                                  {lot.levels.map((l) => `L${l}`).join(",")}
                                  {!lot.isActiveOnDay ? " · Lịch sử" : ""}
                                </span>
                              </label>
                            );
                          })}
                        </div>
                      </div>
                    </div>
                  ) : (
                    <div className="flex flex-wrap items-center gap-1.5">
                      {availableLots.map((lot) => {
                        const checked = effectiveSelectedLotIds.includes(
                          lot.qc_lot_id,
                        );
                        const isOnlyLot =
                          checked && effectiveSelectedLotIds.length === 1;
                        const style = lotStyleByLotId.get(lot.qc_lot_id);
                        const primaryLvl = lot.levels[0];
                        const lvlColor = LEVEL_STYLES[primaryLvl].stroke;
                        return (
                          <label
                            key={lot.qc_lot_id}
                            data-testid={`iqc-lot-chip-${lot.lot_number}`}
                            className={cn(
                              "inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs transition-colors focus-within:outline focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-ring sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                              checked
                                ? "border-primary/40 bg-primary/10 font-semibold text-foreground"
                                : "border-border bg-card text-muted-foreground hover:bg-muted hover:text-foreground",
                            )}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              aria-disabled={isOnlyLot || undefined}
                              onChange={() => toggleLot(lot.qc_lot_id)}
                              className="sr-only"
                            />
                            <span
                              aria-hidden="true"
                              className={cn(
                                "inline-flex size-4 shrink-0 items-center justify-center rounded border",
                                checked
                                  ? "border-primary bg-primary text-primary-foreground"
                                  : "border-input bg-background",
                              )}
                            >
                              {checked ? <Check className="size-3" /> : null}
                            </span>
                            {style ? (
                              <LotShapeIcon symbol={style.symbol} color={lvlColor} />
                            ) : null}
                            <span className="font-mono">{lot.lot_number}</span>
                            {distinctLevelCount > 1 || lot.levels.length < effectiveSelectedLevels.length ? (
                              <span className="rounded bg-background px-1 py-0.5 text-[10px] font-medium text-muted-foreground">
                                {lot.levels.map((l) => `L${l}`).join(",")}
                              </span>
                            ) : null}
                            {!lot.isActiveOnDay ? (
                              <span
                                title="Lô hoặc chuỗi không còn hoạt động tại ngày kết thúc"
                                className="rounded bg-amber-100 px-1 py-0.5 text-[10px] font-medium text-amber-800"
                              >
                                Lịch sử
                              </span>
                            ) : null}
                          </label>
                        );
                      })}

                      {availableLots.length > 1 ? (
                        <button
                          type="button"
                          aria-pressed={allLotsSelected}
                          onClick={selectAllLots}
                          data-testid="iqc-lot-select-all"
                          className={cn(
                            "inline-flex min-h-9 items-center gap-1 rounded-md border px-2.5 py-1 text-xs font-semibold transition-colors sm:min-h-8 [@media(pointer:coarse)]:min-h-11",
                            allLotsSelected
                              ? "border-primary bg-primary/10 text-primary"
                              : "border-dashed border-primary/50 bg-background text-primary hover:bg-primary/5",
                          )}
                        >
                          Tất cả lô
                        </button>
                      ) : null}
                    </div>
                  )}
                </fieldset>
              </div>
            ) : null}

            {dateRangeInvalid ? (
              <Alert variant="destructive" id="iqc-chart-date-error">
                <AlertCircle className="size-4" aria-hidden="true" />
                <AlertDescription>
                  Ngày bắt đầu không được lớn hơn ngày kết thúc.
                </AlertDescription>
              </Alert>
            ) : null}
          </search>
        </CardContent>
      </Card>

      {/* Nội dung biểu đồ chính */}
      {chainsQuery.isError ? (
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
            <span>
              {chainsQuery.error instanceof ApiError
                ? chainsQuery.error.detail
                : "Không thể tải danh sách chuỗi biểu đồ IQC."}
            </span>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void chainsQuery.refetch()}
              className="min-h-8 text-xs [@media(pointer:coarse)]:min-h-11"
            >
              Thử lại
            </Button>
          </AlertDescription>
        </Alert>
      ) : chainsQuery.isLoading ? (
        <div
          className="flex min-h-[240px] items-center justify-center gap-2 rounded-md border border-border bg-card text-xs text-muted-foreground"
          role="status"
        >
          <Loader2
            className="size-4 animate-spin text-primary"
            aria-hidden="true"
          />
          <span>Đang tải danh sách chuỗi biểu đồ…</span>
        </div>
      ) : modeChains.length === 0 ? (
        <Card>
          <CardContent className="flex flex-col items-center justify-center gap-2 py-10 text-center">
            <Layers
              className="size-8 text-muted-foreground/60"
              aria-hidden="true"
            />
            <p className="text-sm font-semibold text-foreground">
              {chartMode === "lj"
                ? "Chưa có chuỗi xét nghiệm Định lượng (Levey-Jennings) đang hoạt động"
                : "Chưa có chuỗi xét nghiệm Bán định lượng / Định tính (Step Chart) đang hoạt động"}
            </p>
            <p className="max-w-md text-xs text-muted-foreground">
              Bạn có thể chuyển sang chế độ biểu đồ còn lại hoặc cấu hình thêm
              chuỗi nội kiểm trong Danh mục XN &amp; Lô QC.
            </p>
            {chartMode === "step" && quantCount > 0 ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setChartMode("lj")}
              >
                Chuyển sang Levey-Jennings ({quantCount})
              </Button>
            ) : null}
            {chartMode === "lj" && stepCount > 0 ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setChartMode("step")}
              >
                Chuyển sang Step Chart ({stepCount})
              </Button>
            ) : null}
          </CardContent>
        </Card>
      ) : primaryChain ? (
        <>
          {/* Dải chỉ số tổng quan nhanh */}
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6">
            <div className="rounded-md border border-border bg-card px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Tổng điểm</div>
              <div className="mt-0.5 text-base font-bold tabular-nums text-foreground">
                {stats.total}
              </div>
            </div>
            <div
              className="rounded-md border border-border bg-card px-3 py-2"
              title={
                stats.excluded > 0
                  ? `Tính trên ${stats.validTotal} điểm hợp lệ (đã loại trừ ${stats.excluded} điểm)`
                  : undefined
              }
            >
              <div className="text-[11px] text-muted-foreground">
                Tỷ lệ Đạt{stats.excluded > 0 ? " (hợp lệ)" : ""}
              </div>
              <div
                className={cn(
                  "mt-0.5 text-base font-bold tabular-nums",
                  stats.passPct === null
                    ? "text-muted-foreground"
                    : stats.passPct >= 95
                      ? "text-success"
                      : stats.passPct >= 80
                        ? "text-amber-700"
                        : "text-destructive",
                )}
              >
                {stats.passPct !== null ? `${stats.passPct.toFixed(1)}%` : "—"}
              </div>
            </div>
            <div className="rounded-md border border-border bg-card px-3 py-2">
              <div className="text-[11px] text-muted-foreground">
                Cảnh báo / Từ chối
              </div>
              <div className="mt-0.5 flex items-baseline gap-1.5 text-base font-bold tabular-nums">
                <span className="text-amber-700">{stats.warn}</span>
                <span className="text-xs font-normal text-muted-foreground">
                  /
                </span>
                <span className="text-destructive">{stats.reject}</span>
              </div>
            </div>
            <div className="rounded-md border border-border bg-card px-3 py-2">
              <div className="text-[11px] text-muted-foreground">
                Loại trừ (/!\)
              </div>
              <div className="mt-0.5 text-base font-bold tabular-nums text-amber-800">
                {stats.excluded}
              </div>
            </div>
            <div className="col-span-2 rounded-md border border-border bg-card px-3 py-2">
              <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
                <span>
                  {activeChartChains.length > 1
                    ? "Phạm vi kết hợp đang hiển thị"
                    : chartMode === "lj"
                      ? "Mốc mục tiêu hiện hành"
                      : "Đích Step Chart hiện hành"}
                </span>
                {allTargets.length > 1 ? (
                  <Badge variant="super" className="px-1.5 py-0 text-[10px]">
                    {allTargets.length} mốc
                  </Badge>
                ) : null}
              </div>
              {activeChartChains.length > 1 ? (
                <div className="mt-0.5 flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-xs tabular-nums text-foreground">
                  <span>
                    <strong>{distinctLevelCount}</strong> mức (
                    {activeLevels.map((l) => `L${l}`).join(", ")})
                  </span>
                  <span className="text-muted-foreground">·</span>
                  <span>
                    <strong>{distinctLotCount}</strong> lô QC
                  </span>
                  <span className="text-muted-foreground">·</span>
                  <span>
                    <strong>{visibleSeriesList.length}</strong>/{seriesList.length}{" "}
                    chuỗi bật
                  </span>
                </div>
              ) : latestTarget ? (
                chartMode === "lj" ? (
                  <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs tabular-nums text-foreground">
                    <span>
                      Mean:{" "}
                      <strong>
                        {formatClinicalNumber(latestTarget.target_mean, 2, 4)}
                      </strong>
                    </span>
                    <span>
                      SD:{" "}
                      <strong>
                        {formatClinicalNumber(latestTarget.target_sd, 3, 4)}
                      </strong>
                    </span>
                    <span
                      title={
                        latestTarget.tea_percent === null
                          ? "Mốc mục tiêu lịch sử chưa có snapshot TEa%"
                          : `TEa = ${latestTarget.tea_percent}%`
                      }
                    >
                      TEa:{" "}
                      <strong>
                        {formatTeaCompact(latestTarget.tea_percent)}
                      </strong>
                    </span>
                  </div>
                ) : latestTarget.step_target ? (
                  <div className="mt-0.5 flex flex-wrap items-center gap-x-2 text-xs text-foreground">
                    <span>
                      Đích:{" "}
                      <strong className="text-success">
                        {latestTarget.step_target.expected}
                      </strong>
                    </span>
                    <span className="text-muted-foreground">·</span>
                    <span>±{latestTarget.step_target.tolerance_steps} bậc</span>
                  </div>
                ) : (
                  <div className="mt-0.5 text-xs text-amber-800">
                    Chưa thiết lập mục tiêu theo bậc
                  </div>
                )
              ) : (
                <div className="mt-0.5 text-xs text-amber-800">
                  Chưa có mục tiêu
                </div>
              )}
            </div>
          </div>

          {/* Cảnh báo nhẹ khi 1 Mức + nhiều Lô chạy trùng ngày có Mean/SD chênh lệch ở chế độ Giá trị thực */}
          {lotOverlapDisparity.hasDisparity && lotOverlapDisparity.detail ? (
            <Alert
              data-testid="iqc-lot-disparity-warning"
              className="border-amber-300 bg-amber-50/90 text-amber-950"
            >
              <AlertTriangle
                className="size-4 text-amber-700"
                aria-hidden="true"
              />
              <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <span>{lotOverlapDisparity.detail}</span>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    setUserChoseLjScale(true);
                    setLjScale("sdi");
                  }}
                  className="min-h-8 border-amber-400 bg-white text-xs text-amber-900 hover:bg-amber-100 [@media(pointer:coarse)]:min-h-11"
                >
                  Chuyển về Z-score (SDI)
                </Button>
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Khung Biểu đồ chính */}
          <Card className="min-w-0">
            <CardHeader className="border-b border-border px-4 py-3">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                  <CardTitle className="flex flex-wrap items-center gap-2 text-sm sm:text-base">
                    <span>
                      {primaryChain.test_code} — {primaryChain.test_name}
                    </span>
                    {activeLevels.map((lvl) => (
                      <span
                        key={lvl}
                        className="inline-flex items-center gap-1 rounded px-2 py-0.5 font-mono text-[11px] font-semibold text-white"
                        style={{ backgroundColor: LEVEL_STYLES[lvl].stroke }}
                      >
                        Mức {lvl}
                      </span>
                    ))}
                    {primaryChain.unit ? (
                      <Badge variant="outline" className="font-mono text-[11px]">
                        {primaryChain.unit}
                      </Badge>
                    ) : null}
                  </CardTitle>
                  <CardDescription className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs">
                    <span>{primaryChain.equipment_name}</span>
                    <span>·</span>
                    <span>
                      {distinctLotCount > 1
                        ? `${distinctLotCount} lô QC (${
                            activeChartChains.every((c) => c.reset_on_lot_change)
                              ? "tách đường khi đổi lô"
                              : activeChartChains.every(
                                    (c) => !c.reset_on_lot_change,
                                  )
                                ? "nối liên tục qua lô"
                                : "theo cấu hình từng lô"
                          })`
                        : `Lô ${primaryChain.lot_number}`}
                    </span>
                    <span>·</span>
                    <span className="tabular-nums">
                      {formatDateVn(fromDate)} – {formatDateVn(toDate)}
                    </span>
                  </CardDescription>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  {hiddenSeries.size > 0 ? (
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => setHiddenSeries(new Set())}
                      className="min-h-8 text-xs [@media(pointer:coarse)]:min-h-11"
                    >
                      Hiện tất cả ({seriesList.length})
                    </Button>
                  ) : null}
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => {
                      loadMoreGenRef.current += 1;
                      loadingMoreRef.current = false;
                      setLoadingMore(false);
                      setExtraPagesByChain({});
                      void queryClient.invalidateQueries({
                        queryKey: ["mod003-iqc", "chart"],
                      });
                    }}
                    disabled={chartLoading || loadingMore}
                    className="min-h-8 text-xs [@media(pointer:coarse)]:min-h-11"
                  >
                    <RefreshCw
                      className={cn("size-3.5", chartLoading && "animate-spin")}
                      aria-hidden="true"
                    />
                    Tải lại
                  </Button>
                </div>
              </div>
            </CardHeader>

            <CardContent className="space-y-3 p-3 sm:p-4">
              {chartError ? (
                <Alert variant="destructive">
                  <AlertCircle className="size-4" aria-hidden="true" />
                  <AlertDescription>
                    {chartError instanceof ApiError
                      ? chartError.detail
                      : "Không thể tải dữ liệu biểu đồ IQC."}
                  </AlertDescription>
                </Alert>
              ) : chartLoading ? (
                <div
                  className="flex min-h-[340px] items-center justify-center gap-2 text-xs text-muted-foreground"
                  role="status"
                >
                  <Loader2
                    className="size-4 animate-spin text-primary"
                    aria-hidden="true"
                  />
                  <span>Đang dựng biểu đồ nội kiểm…</span>
                </div>
              ) : (
                <>
                  <IqcChartsCanvas
                    chartMode={chartMode}
                    ljScale={effectiveLjScale}
                    stepScale={effectiveStepScale}
                    title={`${primaryChain.test_code} ${activeLevels.map((l) => `L${l}`).join("+")}`}
                    unit={primaryChain.unit}
                    seriesList={seriesList}
                    stepCompatibility={stepCompatibility}
                    fallbackTarget={latestTarget}
                    hiddenSeries={hiddenSeries}
                    onHiddenSeriesChange={setHiddenSeries}
                    isViewer={isViewer}
                    hasCapaModule={hasCapaModule}
                    onSelectPoint={openPointDrawer}
                  />

                  {/* Quy ước trực quan: Màu = Mức QC · Hình & Nét = Lô QC · Viền/hào quang = Vi phạm */}
                  <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-2.5 text-[11px] text-muted-foreground">
                    <div className="flex flex-wrap items-center gap-x-3.5 gap-y-1.5">
                      {activeLevels.map((lvl) => (
                        <span
                          key={lvl}
                          className="inline-flex items-center gap-1.5 font-medium text-foreground"
                        >
                          <span
                            aria-hidden="true"
                            className="inline-block size-2.5 rounded-full"
                            style={{
                              backgroundColor: LEVEL_STYLES[lvl].stroke,
                            }}
                          />
                          Mức {lvl}
                        </span>
                      ))}

                      {legendLotStyleGuide.map(({ style, lots }) => (
                        <span
                          key={style.rank}
                          className="inline-flex items-center gap-1"
                        >
                          <LotShapeIcon symbol={style.symbol} color="#334155" />
                          <LineDashGlyph
                            lineType={style.lineType}
                            color="#334155"
                          />
                          <span className="font-mono text-[10px]">
                            {lots.join(", ")}
                          </span>
                        </span>
                      ))}

                      <span className="inline-flex items-center gap-1">
                        <span
                          aria-hidden="true"
                          className="inline-block size-2.5 rounded-full border-2 border-warning bg-primary shadow-[0_0_5px_rgba(217,119,6,0.65)]"
                        />
                        Cảnh báo
                      </span>
                      <span className="inline-flex items-center gap-1">
                        <span
                          aria-hidden="true"
                          className="inline-block size-2.5 rounded-full border-2 border-destructive bg-primary shadow-[0_0_5px_rgba(220,38,38,0.7)]"
                        />
                        Từ chối
                      </span>
                      <span className="inline-flex items-center gap-1 font-medium text-amber-800">
                        <span
                          aria-hidden="true"
                          className="inline-block size-2.5 rounded-full border-2 border-amber-700 bg-white"
                        />
                        Điểm rỗng (/!\): Loại trừ &amp; ngắt nối
                      </span>
                      <span className="inline-flex items-center gap-1">
                        <span
                          aria-hidden="true"
                          className="inline-block w-3 border-t-2 border-dashed border-primary"
                        />
                        Đổi lô
                      </span>
                      <span className="inline-flex items-center gap-1">
                        <span
                          aria-hidden="true"
                          className="inline-block w-3 border-t-2 border-dashed border-super"
                        />
                        Đổi mốc mục tiêu
                      </span>
                    </div>
                    {!simplified ? (
                      <span>
                        Bấm chú giải trên đồ thị để ẩn/hiện chuỗi; nhấn vào điểm
                        để ghi chú / tạo SKPH.
                      </span>
                    ) : null}
                  </div>

                  {loadMoreError ? (
                    <Alert variant="destructive">
                      <AlertCircle className="size-4" aria-hidden="true" />
                      <AlertDescription>{loadMoreError}</AlertDescription>
                    </Alert>
                  ) : null}

                  {hasNextPage ? (
                    <div className="flex justify-center pt-1">
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        disabled={loadingMore}
                        onClick={() => void handleLoadMore()}
                        className="min-h-8 [@media(pointer:coarse)]:min-h-11"
                      >
                        {loadingMore ? (
                          <Loader2
                            className="size-3.5 animate-spin"
                            aria-hidden="true"
                          />
                        ) : null}
                        Tải thêm điểm lịch sử
                      </Button>
                    </div>
                  ) : null}
                </>
              )}
            </CardContent>
          </Card>

          {/* Bảng tóm tắt thống kê theo từng nhóm (Mức QC · Lô QC) đang hiển thị */}
          <Card className="min-w-0" data-testid="iqc-chart-summary-card">
            <CardHeader className="border-b border-border px-4 py-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <CardTitle className="text-sm">
                  Tóm tắt thống kê theo nhóm (Mức QC · Lô QC) đang hiển thị (
                  {summaryStatsRows.length})
                </CardTitle>
                {chartMode === "lj" && primaryChain.unit ? (
                  <span className="font-mono text-xs text-muted-foreground">
                    Đơn vị: {primaryChain.unit}
                  </span>
                ) : null}
              </div>
            </CardHeader>
            <CardContent className="p-3 sm:p-4">
              {summaryStatsRows.length === 0 ? (
                <p className="py-4 text-center text-xs text-muted-foreground">
                  Tất cả các chuỗi đang bị ẩn trên chú giải biểu đồ. Bấm vào tên
                  chuỗi ở chú giải phía trên để hiển thị lại.
                </p>
              ) : (
                <div
                  tabIndex={0}
                  role="region"
                  aria-labelledby="iqc-chart-summary-caption"
                  className="clinical-table-wrap max-h-[340px]"
                >
                  <table
                    className="clinical-table border-separate border-spacing-0"
                    data-testid="iqc-chart-summary-table"
                  >
                    <caption id="iqc-chart-summary-caption" className="sr-only">
                      Bảng tóm tắt thống kê nội kiểm theo từng nhóm Mức QC và Lô QC
                      đang hiển thị trên biểu đồ
                    </caption>
                    <thead>
                      <tr>
                        <th scope="col">Mức QC · Lô QC</th>
                        <th scope="col">Khoảng ngày</th>
                        <th scope="col" className="num-col">
                          Số điểm (hợp lệ / loại trừ)
                        </th>
                        {chartMode === "lj" ? (
                          <>
                            <th scope="col" className="num-col">
                              Mean đích / thực tế
                            </th>
                            <th scope="col" className="num-col">
                              SD (đích / thực)
                            </th>
                            <th scope="col" className="num-col">
                              CV%
                            </th>
                            <th scope="col" className="num-col">
                              TEa
                            </th>
                          </>
                        ) : (
                          <>
                            <th scope="col">Đích bậc / Dung sai</th>
                            <th scope="col" className="num-col">
                              Tỷ lệ đạt bậc
                            </th>
                          </>
                        )}
                        <th scope="col" className="num-col">
                          Số vi phạm
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {summaryStatsRows.map((row) => (
                        <tr key={row.chainId}>
                          <th
                            scope="row"
                            className="whitespace-nowrap font-normal text-foreground"
                          >
                            <div className="flex items-center gap-1.5">
                              <LotShapeIcon
                                symbol={row.lotStyle.symbol}
                                color={row.levelStyle.stroke}
                              />
                              <span
                                className="font-semibold"
                                style={{ color: row.levelStyle.stroke }}
                              >
                                Mức {row.levelNo}
                              </span>
                              <span className="text-muted-foreground">·</span>
                              <span className="font-mono text-xs font-medium">
                                {row.lotNumber}
                              </span>
                              {!row.isActiveOnDay ? (
                                <Badge
                                  variant="warning"
                                  title="Lô hoặc chuỗi không còn hoạt động tại ngày kết thúc"
                                  className="px-1 py-0 text-[10px]"
                                >
                                  Lịch sử
                                </Badge>
                              ) : null}
                            </div>
                          </th>
                          <td className="whitespace-nowrap tabular-nums text-xs text-muted-foreground">
                            {row.dateRangeLabel}
                          </td>
                          <td
                            className="num-col text-xs"
                            title={
                              row.lowNWarning
                                ? `CLSI C24 khuyến nghị tối thiểu 20 điểm hợp lệ (hiện có ${row.validCount})`
                                : undefined
                            }
                          >
                            <span className="font-semibold text-foreground">
                              {row.validCount}
                            </span>
                            <span className="text-muted-foreground"> / </span>
                            <span
                              className={cn(
                                row.excludedCount > 0
                                  ? "font-semibold text-amber-800"
                                  : "text-muted-foreground",
                              )}
                            >
                              {row.excludedCount}
                            </span>
                          </td>
                          {chartMode === "lj" ? (
                            <>
                              <td
                                className="num-col text-xs"
                                title={
                                  row.targetCount > 1
                                    ? `Mean đích hiển thị theo mốc mới nhất trong ${row.targetCount} mốc hiệu lực`
                                    : undefined
                                }
                              >
                                <span className="text-muted-foreground">
                                  {formatClinicalNumber(row.targetMean, 2, 4)}
                                </span>
                                <span className="text-muted-foreground"> / </span>
                                <span className="font-semibold text-foreground">
                                  {formatClinicalNumber(row.observedMean, 2, 4)}
                                </span>
                                {row.targetCount > 1 ? (
                                  <span className="ml-1 text-[10px] text-super">
                                    ({row.targetCount}m)
                                  </span>
                                ) : null}
                              </td>
                              <td className="num-col text-xs">
                                <span className="text-muted-foreground">
                                  {formatClinicalNumber(row.targetSd, 3, 4)}
                                </span>
                                <span className="text-muted-foreground"> / </span>
                                <span className="font-semibold text-foreground">
                                  {formatClinicalNumber(row.observedSd, 3, 4)}
                                </span>
                              </td>
                              <td className="num-col text-xs font-medium">
                                {row.cvPct !== null
                                  ? `${row.cvPct.toFixed(2)}%`
                                  : "—"}
                              </td>
                              <td className="num-col text-xs">
                                {formatTeaCompact(row.teaPercent)}
                              </td>
                            </>
                          ) : (
                            <>
                              <td className="whitespace-nowrap text-xs">
                                {row.stepExpected ? (
                                  <span>
                                    <strong className="text-success">
                                      {row.stepExpected}
                                    </strong>{" "}
                                    <span className="text-muted-foreground">
                                      (±{row.stepTolerance ?? 0} bậc)
                                    </span>
                                  </span>
                                ) : (
                                  <span className="text-muted-foreground">—</span>
                                )}
                              </td>
                              <td
                                className={cn(
                                  "num-col text-xs font-semibold",
                                  row.stepPassPct === null
                                    ? "text-muted-foreground"
                                    : row.stepPassPct >= 95
                                      ? "text-success"
                                      : row.stepPassPct >= 80
                                        ? "text-amber-700"
                                        : "text-destructive",
                                )}
                              >
                                {row.stepPassPct !== null
                                  ? `${row.stepPassPct.toFixed(1)}%`
                                  : "—"}
                              </td>
                            </>
                          )}
                          <td
                            className="num-col text-xs"
                            title={
                              row.ruleViolationCount > row.violatedPointCount
                                ? `${row.violatedPointCount} điểm vi phạm (tổng ${row.ruleViolationCount} lượt luật kích hoạt)`
                                : undefined
                            }
                          >
                            {row.violatedPointCount === 0 ? (
                              <span className="font-medium text-success">0</span>
                            ) : (
                              <span className="inline-flex items-center justify-end gap-1">
                                <strong className="text-destructive">
                                  {row.violatedPointCount}
                                </strong>
                                <span className="text-[11px] text-muted-foreground">
                                  ({row.warningCount} CB · {row.rejectCount} TC)
                                </span>
                              </span>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </CardContent>
          </Card>

          {/* Danh sách các điểm vi phạm / loại trừ / có ghi chú trong khung biểu đồ */}
          {anomalyRows.length > 0 ? (
            <Card className="min-w-0">
              <CardHeader className="border-b border-border px-4 py-2.5">
                <CardTitle className="text-sm">
                  Điểm cần lưu ý trong khoảng ngày ({anomalyRows.length})
                </CardTitle>
              </CardHeader>
              <CardContent className="p-3 sm:p-4">
                <div
                  tabIndex={0}
                  role="region"
                  aria-labelledby="iqc-chart-anomaly-caption"
                  className="clinical-table-wrap max-h-[300px]"
                >
                  <table className="clinical-table border-separate border-spacing-0">
                    <caption id="iqc-chart-anomaly-caption" className="sr-only">
                      Danh sách điểm vi phạm, loại trừ hoặc có ghi chú trên biểu đồ
                    </caption>
                    <thead>
                      <tr>
                        <th scope="col">Thời điểm</th>
                        <th scope="col">Mức · Lô QC</th>
                        <th scope="col" className="num-col">
                          Kết quả
                        </th>
                        {chartMode === "lj" ? (
                          <th scope="col" className="num-col">
                            Z-score
                          </th>
                        ) : null}
                        <th scope="col">Đánh giá / Luật</th>
                        <th scope="col">Loại trừ / Ghi chú</th>
                        <th scope="col">Người thực hiện</th>
                        {showAnomalyCapaCol ? <th scope="col">SKPH</th> : null}
                      </tr>
                    </thead>
                    <tbody>
                      {anomalyRows.map((item) => {
                        const pt = item.point;
                        const stKey = normalizeRunStatus(pt.status);
                        const stMeta = IQC_STATUS_META[stKey];
                        const linkedCapa =
                          findLinkedCapa(pt.violations) ??
                          batchCapaMap.get(pt.batch_id) ??
                          null;
                        const lvlStyle = LEVEL_STYLES[item.levelNo];
                        return (
                          <tr
                            key={pt.id}
                            onClick={() => openPointDrawer(item)}
                            className="cursor-pointer"
                          >
                            <td className="whitespace-nowrap tabular-nums text-xs">
                              <button
                                type="button"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  openPointDrawer(item);
                                }}
                                className="inline-flex min-h-7 items-center rounded py-0.5 text-left hover:text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring [@media(pointer:coarse)]:min-h-11"
                              >
                                {formatDateTimeVn(pt.measured_at)}
                              </button>
                            </td>
                            <td className="whitespace-nowrap text-xs">
                              <span
                                className="mr-1.5 inline-block size-2 rounded-full"
                                style={{ backgroundColor: lvlStyle.stroke }}
                                aria-hidden="true"
                              />
                              <span className="font-semibold">
                                L{item.levelNo}
                              </span>
                              <span className="mx-1 text-muted-foreground">
                                ·
                              </span>
                              <span className="font-mono">{item.lotNumber}</span>
                            </td>
                            <td className="num-col font-semibold">
                              {chartMode === "lj"
                                ? `${formatClinicalNumber(pt.value, 2, 4)}${primaryChain.unit ? ` ${primaryChain.unit}` : ""}`
                                : pt.qual_value ?? "—"}
                            </td>
                            {chartMode === "lj" ? (
                              <td className="num-col text-xs">
                                {formatZScore(pt.z_score)}
                              </td>
                            ) : null}
                            <td>
                              <div className="flex flex-wrap items-center gap-1">
                                <Badge variant={stMeta.variant}>
                                  {stMeta.label}
                                </Badge>
                                {pt.violations.map((v) => (
                                  <Badge
                                    key={v.id}
                                    variant={
                                      v.severity === "REJECT"
                                        ? "destructive"
                                        : "warning"
                                    }
                                  >
                                    {formatRuleBadgeLabel(v.rule_code, v.scope)}
                                  </Badge>
                                ))}
                              </div>
                            </td>
                            <td className="max-w-[240px]">
                              <div className="flex flex-wrap items-center gap-1">
                                {pt.is_excluded ? (
                                  <Badge
                                    variant="warning"
                                    title={pt.exclude_reason ?? undefined}
                                  >
                                    Loại trừ (/!\)
                                  </Badge>
                                ) : null}
                                {pt.is_locked ? (
                                  <Badge variant="super">
                                    <Lock
                                      className="size-3"
                                      aria-hidden="true"
                                    />
                                    Chốt sổ
                                  </Badge>
                                ) : null}
                                {pt.corrective_note ? (
                                  <span
                                    className="truncate text-[11px] text-muted-foreground"
                                    title={pt.corrective_note}
                                  >
                                    {pt.corrective_note}
                                  </span>
                                ) : null}
                              </div>
                            </td>
                            <td className="whitespace-nowrap text-xs">
                              {pt.actor_name?.trim() || "—"}
                            </td>
                            {showAnomalyCapaCol ? (
                              <td
                                className="whitespace-nowrap"
                                onClick={(e) => e.stopPropagation()}
                              >
                                {linkedCapa ? (
                                  hasCapaModule ? (
                                    <Link
                                      to={`/capa?id=${encodeURIComponent(linkedCapa.id)}`}
                                      className="inline-flex min-h-7 items-center gap-1 rounded border border-super/30 bg-super/10 px-2 py-0.5 font-mono text-[11px] font-semibold text-super hover:bg-super/15 [@media(pointer:coarse)]:min-h-11"
                                    >
                                      {linkedCapa.ticket_code ?? "Xem SKPH"}
                                      <ExternalLink
                                        className="size-3"
                                        aria-hidden="true"
                                      />
                                    </Link>
                                  ) : (
                                    <Badge
                                      variant="super"
                                      className="font-mono text-[11px]"
                                    >
                                      {linkedCapa.ticket_code ?? "Đã liên kết"}
                                    </Badge>
                                  )
                                ) : !isViewer ? (
                                  <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    onClick={() => openPointDrawer(item)}
                                    className="min-h-7 px-2 text-[11px] [@media(pointer:coarse)]:min-h-11"
                                  >
                                    Chi tiết
                                  </Button>
                                ) : (
                                  <span className="text-xs text-muted-foreground">
                                    —
                                  </span>
                                )}
                              </td>
                            ) : null}
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </CardContent>
            </Card>
          ) : null}
        </>
      ) : null}

      {/* Right Drawer chi tiết điểm / ghi chú Quick-Pick / liên kết CAPA */}
      <IqcPointDetailDrawer
        open={Boolean(selectedPointCtx)}
        onClose={() => setSelectedPointCtx(null)}
        context={selectedPointCtx}
        isViewer={isViewer}
        canWrite={canWrite}
        canManageIqc={canManageIqc}
        hasCapaModule={hasCapaModule}
        onNoteUpdated={(runId, correctiveNote) => {
          setSelectedPointCtx((prev) =>
            prev && prev.point.id === runId
              ? {
                  ...prev,
                  point: { ...prev.point, corrective_note: correctiveNote },
                }
              : prev,
          );
          setExtraPagesByChain((prev) => {
            let changed = false;
            const next: typeof prev = {};
            for (const [cid, entry] of Object.entries(prev)) {
              const hasPoint = entry.points.some((p) => p.id === runId);
              if (hasPoint) {
                changed = true;
                next[cid] = {
                  ...entry,
                  points: entry.points.map((p) =>
                    p.id === runId
                      ? { ...p, corrective_note: correctiveNote }
                      : p,
                  ),
                };
              } else {
                next[cid] = entry;
              }
            }
            return changed ? next : prev;
          });
        }}
        onCapaCreated={(link) => {
          setSessionCapaByBatch((prev) => ({
            ...prev,
            [link.iqc_batch_id]: {
              id: link.id,
              ticket_code: link.ticket_code,
            },
          }));
        }}
      />

      {/* Right Drawer thiết lập mục tiêu bậc (SEMI_QUANT / QUAL) */}
      {canManageIqc && !isViewer && chartMode === "step" ? (
        <StepTargetDrawer
          open={stepTargetOpen}
          onClose={() => setStepTargetOpen(false)}
          chain={primaryChain}
          defaultDate={toDate}
        />
      ) : null}
    </div>
  );
}
