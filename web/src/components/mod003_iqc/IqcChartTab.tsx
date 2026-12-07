import * as React from "react";
import { Link } from "react-router-dom";
import { useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  AlertCircle,
  AlertTriangle,
  ExternalLink,
  GitCommitHorizontal,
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
  formatNumCompact,
  formatRuleBadgeLabel,
  formatTeaCompact,
  formatZScore,
  normalizeRunStatus,
  shiftIsoDate,
  vietnamTodayIso,
} from "@/components/mod003_iqc/constants";
import {
  IqcChartsCanvas,
  type PlottedIqcPoint,
} from "@/components/mod003_iqc/IqcChartsCanvas";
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

export function IqcChartTab({
  isViewer,
  canWrite,
  canManageIqc,
  hasCapaModule,
  simplified,
  initialSelection,
}: IqcChartTabProps) {
  const queryClient = useQueryClient();
  const [todayVn, setTodayVn] = React.useState<string>(() => vietnamTodayIso());

  // Chế độ biểu đồ: Levey-Jennings (QUANT) | Step Chart (SEMI_QUANT / QUAL)
  const [chartMode, setChartMode] = React.useState<"lj" | "step">(() =>
    initialSelection?.dataType && initialSelection.dataType !== "QUANT"
      ? "step"
      : "lj",
  );
  const [ljScale, setLjScale] = React.useState<"value" | "sdi">("value");
  const [userChoseScale, setUserChoseScale] = React.useState(false);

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
  const [levelNo, setLevelNo] = React.useState<1 | 2 | 3>(
    initialSelection?.levelNo ?? 1,
  );
  // "__ALL__" cho phép nối nhiều lô cùng máy/XN/mức để hiện vạch đổi lô & tôn trọng reset_on_lot_change
  const [lotFilter, setLotFilter] = React.useState<string>(
    initialSelection?.lotId ?? "__ALL__",
  );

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

  // Drawers
  const [selectedPointCtx, setSelectedPointCtx] =
    React.useState<SelectedIqcPointContext | null>(null);
  const [stepTargetOpen, setStepTargetOpen] = React.useState(false);
  const [sessionCapaByBatch, setSessionCapaByBatch] = React.useState<
    Record<string, LinkedCapaInfo>
  >({});

  // Đồng bộ nếu người dùng bấm "Xem biểu đồ" từ Tab 1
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
    if (initialSelection.levelNo) setLevelNo(initialSelection.levelNo);
    if (initialSelection.lotId) setLotFilter(initialSelection.lotId);
  }, [initialSelection]);

  // Nạp danh sách chuỗi hoạt động tại ngày kết thúc toDate
  const chainsQuery = useQuery({
    queryKey: ["mod003-iqc", "active-chains", toDate],
    queryFn: () => apiClient.listActiveIqcChains({ on: toDate }),
  });

  const historicalId = initialSelection?.chainId;
  const historicalChain = useQuery({
    queryKey: ["mod003-iqc", "historical-chain", historicalId, toDate],
    queryFn: () => apiClient.listActiveIqcChains({ on: toDate, historical_id: historicalId }),
    enabled: Boolean(historicalId),
  });
  const awaitingHistorical = Boolean(historicalId) && historicalChain.isPending;
  const allChains = React.useMemo(() => {
    const active = chainsQuery.data?.items ?? EMPTY_CHAINS;
    const selected = historicalChain.data?.items[0];
    return selected && !active.some((chain) => chain.id === selected.id) ? [...active, selected] : active;
  }, [chainsQuery.data, historicalChain.data]);

  // Lọc chuỗi tương thích theo chế độ biểu đồ (Levey-Jennings = QUANT; Step Chart = SEMI_QUANT / QUAL)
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

  // Tùy chọn Máy -> Xét nghiệm (cho phép "Tất cả máy" để chọn nhanh mọi xét nghiệm trong 1 chạm)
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
  }, [chainsQuery.isLoading, chainsQuery.data, awaitingHistorical, equipmentOptions, equipmentId]);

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
  }, [chainsQuery.isLoading, chainsQuery.data, awaitingHistorical, selectedTestOption, selectedTestKey]);

  const effectiveEquipmentId = selectedTestOption?.equipment_id ?? equipmentId;
  const effectiveTestId = selectedTestOption?.test_id ?? "";
  const effectiveMethodName = selectedTestOption?.method_name ?? null;

  const availableLevels = React.useMemo<Array<1 | 2 | 3>>(() => {
    const set = new Set<1 | 2 | 3>();
    for (const c of modeChains) {
      if (
        c.equipment_id === effectiveEquipmentId &&
        c.test_id === effectiveTestId &&
        (c.method_name ?? null) === effectiveMethodName
      ) {
        set.add(c.level_no);
      }
    }
    return Array.from(set).sort((a, b) => a - b);
  }, [modeChains, effectiveEquipmentId, effectiveTestId, effectiveMethodName]);

  React.useEffect(() => {
    if (availableLevels.length === 0 || awaitingHistorical) return;
    if (historicalChain.data?.items.some((chain) =>
      chain.level_no === levelNo && chain.qc_lot_id === lotFilter &&
      chain.equipment_id === effectiveEquipmentId && chain.test_id === effectiveTestId &&
      chain.method_name === effectiveMethodName)) return;
    const currentHasTarget = modeChains.some(
      (c) =>
        c.equipment_id === effectiveEquipmentId &&
        c.test_id === effectiveTestId &&
        (c.method_name ?? null) === effectiveMethodName &&
        c.level_no === levelNo &&
        Boolean(c.target),
    );
    if (!availableLevels.includes(levelNo) || !currentHasTarget) {
      const levelWithTarget = availableLevels.find((lvl) =>
        modeChains.some(
          (c) =>
            c.equipment_id === effectiveEquipmentId &&
            c.test_id === effectiveTestId &&
            (c.method_name ?? null) === effectiveMethodName &&
            c.level_no === lvl &&
            Boolean(c.target),
        ),
      );
      const preferred = levelWithTarget ?? availableLevels[0];
      if (preferred !== levelNo && !availableLevels.includes(levelNo)) {
        setLevelNo(preferred);
      } else if (levelWithTarget && !currentHasTarget && levelNo !== levelWithTarget) {
        // Chỉ tự nhảy sang mức có mục tiêu khi đổi xét nghiệm / chế độ biểu đồ
        setLevelNo(levelWithTarget);
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    effectiveEquipmentId,
    effectiveTestId,
    effectiveMethodName,
    chartMode,
    awaitingHistorical,
    historicalChain.data,
    availableLevels.join(","),
  ]);

  const chainsForLevel = React.useMemo(
    () =>
      modeChains.filter(
        (c) =>
          c.equipment_id === effectiveEquipmentId &&
          c.test_id === effectiveTestId &&
          (c.method_name ?? null) === effectiveMethodName &&
          c.level_no === levelNo,
      ),
    [modeChains, effectiveEquipmentId, effectiveTestId, effectiveMethodName, levelNo],
  );

  React.useEffect(() => {
    if (chainsForLevel.length === 0 || awaitingHistorical) return;
    if (chainsForLevel.length === 1) {
      setLotFilter(chainsForLevel[0].qc_lot_id);
      return;
    }
    if (
      lotFilter !== "__ALL__" &&
      !chainsForLevel.some((c) => c.qc_lot_id === lotFilter)
    ) {
      setLotFilter("__ALL__");
    }
  }, [chainsForLevel, lotFilter, awaitingHistorical]);

  const activeChartChains = React.useMemo(() => {
    if (chainsForLevel.length === 0 || awaitingHistorical) return [];
    if (lotFilter === "__ALL__") return chainsForLevel;
    const exact = chainsForLevel.find((chain) => chain.id === historicalId && chain.qc_lot_id === lotFilter);
    if (exact) return [exact];
    return chainsForLevel.filter((c) => c.qc_lot_id === lotFilter);
  }, [chainsForLevel, lotFilter, historicalId, awaitingHistorical]);

  // Reset trang bổ sung khi đổi chuỗi hoặc khoảng ngày (bảo vệ race condition bằng selectionSignatureRef)
  const selectionSignature = `${activeChartChains.map((c) => c.id).join(",")}::${fromDate}::${toDate}`;
  const selectionSignatureRef = React.useRef(selectionSignature);
  selectionSignatureRef.current = selectionSignature;

  React.useEffect(() => {
    setExtraPagesByChain({});
    setLoadMoreError(null);
    setUserChoseScale(false);
    loadingMoreRef.current = false;
    setLoadingMore(false);
  }, [selectionSignature]);

  const dateRangeInvalid = Boolean(fromDate && toDate && fromDate > toDate);

  // Tải dữ liệu biểu đồ cho 1 hoặc nhiều lô (khóa cache tách theo limit = 1000)
  const chartQueries = useQueries({
    queries: activeChartChains.map((chain) => ({
      queryKey: ["mod003-iqc", "chart", chain.id, fromDate, toDate, 1000],
      queryFn: () =>
        apiClient.getIqcChart({
          chain_id: chain.id,
          level_no: chain.level_no,
          from: fromDate,
          to: toDate,
          limit: 1000,
        }),
      enabled: !dateRangeInvalid && Boolean(fromDate && toDate),
    })),
  });

  const chartLoading = awaitingHistorical || chartQueries.some((q) => q.isLoading);
  const chartError = historicalChain.error ?? chartQueries.find((q) => q.error)?.error ?? null;

  // Ghép các điểm & mốc mục tiêu theo thứ tự thời gian, gắn vạch phân tách đổi mục tiêu CLSI C24 / đổi lô QC
  const { plottedPoints, latestTarget, allTargets, hasNextPage } = React.useMemo(() => {
    interface RawEntry {
      point: IqcChartPointDto;
      target: IqcTargetDto | null;
      chain: IqcOperationalChainDto;
    }
    const raw: RawEntry[] = [];
    const collectedTargets: IqcTargetDto[] = [];
    const seenTargetIds = new Set<string>();
    let anyCursor = false;

    activeChartChains.forEach((chain, idx) => {
      const resp = chartQueries[idx]?.data;
      const extra = extraPagesByChain[chain.id];
      const mergedTargets = [
        ...(resp?.targets ?? []),
        ...(extra?.targets ?? []),
      ];
      const targetById = new Map<string, IqcTargetDto>();
      for (const t of mergedTargets) {
        targetById.set(t.id, t);
        if (!seenTargetIds.has(t.id)) {
          seenTargetIds.add(t.id);
          collectedTargets.push(t);
        }
      }
      if (chain.target && !seenTargetIds.has(chain.target.id)) {
        seenTargetIds.add(chain.target.id);
        collectedTargets.push(chain.target);
        targetById.set(chain.target.id, chain.target);
      }

      const mergedPoints = [
        ...(resp?.points ?? []),
        ...(extra?.points ?? []),
      ];
      const seenPointIds = new Set<string>();
      for (const pt of mergedPoints) {
        if (seenPointIds.has(pt.id)) continue;
        seenPointIds.add(pt.id);
        raw.push({
          point: pt,
          target: targetById.get(pt.control_limit_id) ?? chain.target ?? null,
          chain,
        });
      }

      const currentCursor = extra ? extra.nextCursor : (resp?.next_cursor ?? null);
      if (currentCursor) anyCursor = true;
    });

    raw.sort((a, b) => {
      const tDiff =
        Date.parse(a.point.measured_at) - Date.parse(b.point.measured_at);
      if (tDiff !== 0) return tDiff;
      return a.point.id.localeCompare(b.point.id);
    });

    const plotted: PlottedIqcPoint[] = raw.map((entry, idx) => {
      const prev = idx > 0 ? raw[idx - 1] : null;
      let dividerLabel: string | undefined;
      let dividerKind: "lot" | "target" | undefined;
      let breakLineBefore = false;

      if (prev) {
        if (prev.chain.qc_lot_id !== entry.chain.qc_lot_id) {
          const resetLot = entry.chain.reset_on_lot_change;
          breakLineBefore = resetLot;
          dividerKind = "lot";
          dividerLabel = resetLot
            ? `Đổi lô: ${entry.chain.lot_number}`
            : `Đổi lô (nối): ${entry.chain.lot_number}`;
        } else if (prev.point.control_limit_id !== entry.point.control_limit_id) {
          dividerKind = "target";
          dividerLabel = entry.target
            ? `Mốc mới ${formatDateVn(entry.target.effective_from)}`
            : "Đổi mốc mục tiêu";
        }
      }

      return {
        point: entry.point,
        target: entry.target,
        lotNumber: entry.chain.lot_number,
        chainId: entry.chain.id,
        resetOnLotChange: entry.chain.reset_on_lot_change,
        breakLineBefore,
        dividerLabel,
        dividerKind,
      };
    });

    collectedTargets.sort((a, b) =>
      a.effective_from.localeCompare(b.effective_from),
    );
    const fallback =
      activeChartChains[activeChartChains.length - 1]?.target ??
      collectedTargets[collectedTargets.length - 1] ??
      plotted[plotted.length - 1]?.target ??
      null;

    return {
      plottedPoints: plotted,
      latestTarget: fallback,
      allTargets: collectedTargets,
      hasNextPage: anyCursor,
    };
  }, [activeChartChains, chartQueries, extraPagesByChain]);

  // Tự chuyển sang thang Z-score (SDI) khi nối nhiều lô hoặc có nhiều mốc Mean/SD khác nhau (trừ khi người dùng tự chọn)
  React.useEffect(() => {
    if (chartMode !== "lj" || userChoseScale) return;
    const distinctMeans = new Set<string>();
    for (const p of plottedPoints) {
      if (p.target?.target_mean != null && p.target?.target_sd != null) {
        distinctMeans.add(`${p.target.target_mean}:${p.target.target_sd}`);
      }
    }
    setLjScale(distinctMeans.size > 1 ? "sdi" : "value");
  }, [chartMode, plottedPoints, userChoseScale]);

  const batchCapaMap = React.useMemo(() => {
    const map = findBatchCapaFromPoints(plottedPoints.map((p) => p.point));
    for (const [b, info] of Object.entries(sessionCapaByBatch)) {
      map.set(b, info);
    }
    return map;
  }, [plottedPoints, sessionCapaByBatch]);

  // Nạp trang cursor tiếp theo (bỏ qua kết quả nếu bộ lọc/khoảng ngày đã đổi trong lúc tải)
  const handleLoadMore = async () => {
    if (loadingMoreRef.current || loadingMore) return;
    const reqSig = selectionSignatureRef.current;
    loadingMoreRef.current = true;
    setLoadingMore(true);
    setLoadMoreError(null);
    try {
      const updates: Record<
        string,
        {
          points: IqcChartPointDto[];
          targets: IqcTargetDto[];
          nextCursor: IqcChartCursorDto | null;
        }
      > = {};
      await Promise.all(
        activeChartChains.map(async (chain, idx) => {
          const base = chartQueries[idx]?.data;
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
      if (selectionSignatureRef.current !== reqSig) return;
      setExtraPagesByChain((prev) => ({ ...prev, ...updates }));
    } catch (err) {
      if (selectionSignatureRef.current !== reqSig) return;
      setLoadMoreError(
        err instanceof ApiError
          ? err.detail
          : "Không thể tải thêm điểm dữ liệu lịch sử.",
      );
    } finally {
      if (selectionSignatureRef.current === reqSig) {
        loadingMoreRef.current = false;
        setLoadingMore(false);
      }
    }
  };

  // Thống kê nhanh (ISO 15189: tỷ lệ Đạt tính trên các điểm hợp lệ, loại trừ is_excluded)
  const stats = React.useMemo(() => {
    let pass = 0;
    let warn = 0;
    let reject = 0;
    let excluded = 0;
    let validTotal = 0;
    let validPass = 0;
    for (const item of plottedPoints) {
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
    const total = plottedPoints.length;
    const passPct =
      validTotal > 0 ? Math.round((validPass / validTotal) * 1000) / 10 : null;
    return { total, validTotal, pass, warn, reject, excluded, passPct };
  }, [plottedPoints]);

  const primaryChain = activeChartChains[activeChartChains.length - 1] ?? null;
  const anomalyRows = React.useMemo(
    () =>
      [...plottedPoints]
        .filter(
          (item) =>
            item.point.violations.length > 0 ||
            item.point.is_excluded ||
            Boolean(item.point.corrective_note),
        )
        .reverse(),
    [plottedPoints],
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

  return (
    <div className="min-w-0 space-y-4">
      {/* Thanh điều khiển chế độ biểu đồ & bộ lọc */}
      <Card className="min-w-0">
        <CardContent className="space-y-3 p-3 sm:p-4">
          {/* Hàng 1: Chuyển đổi mượt Levey-Jennings ↔ Step Chart + Tùy chọn thang đo / Mốc bậc */}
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
                  "inline-flex shrink-0 items-center gap-1.5 rounded px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-colors",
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
                  "inline-flex shrink-0 items-center gap-1.5 rounded px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-colors",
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
                  aria-label="Thang trục tung Levey-Jennings"
                  className="inline-flex rounded-md border border-border bg-background p-0.5"
                >
                  <button
                    type="button"
                    aria-pressed={ljScale === "value"}
                    onClick={() => {
                      setUserChoseScale(true);
                      setLjScale("value");
                    }}
                    className={cn(
                      "rounded px-2.5 py-1 text-xs font-medium transition-colors",
                      ljScale === "value"
                        ? "bg-card text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground",
                    )}
                  >
                    Giá trị thực
                  </button>
                  <button
                    type="button"
                    aria-pressed={ljScale === "sdi"}
                    onClick={() => {
                      setUserChoseScale(true);
                      setLjScale("sdi");
                    }}
                    className={cn(
                      "rounded px-2.5 py-1 text-xs font-medium transition-colors",
                      ljScale === "sdi"
                        ? "bg-card text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground",
                    )}
                  >
                    Z-score (SDI)
                  </button>
                </div>
              ) : primaryChain && canManageIqc && !isViewer ? (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => setStepTargetOpen(true)}
                  className="h-8 text-xs"
                >
                  <SlidersHorizontal className="size-3.5" aria-hidden="true" />
                  Thiết lập mốc bậc
                </Button>
              ) : null}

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
                        "rounded px-2 py-1 text-[11px] font-medium transition-colors",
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

          {/* Hàng 2: Bộ lọc Máy / Xét nghiệm / Mức QC / Lô QC / Khoảng ngày rộng rãi không cắt lịch */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-12">
            <div className="space-y-1 lg:col-span-3">
              <Label htmlFor="iqc-chart-equipment">Máy xét nghiệm</Label>
              <Select
                id="iqc-chart-equipment"
                value={equipmentId}
                onChange={(e) => setEquipmentId(e.target.value)}
                disabled={equipmentOptions.length === 0}
              >
                <option value="">Tất cả máy ({equipmentOptions.length})</option>
                {equipmentOptions.map((eq) => (
                  <option key={eq.id} value={eq.id}>
                    {eq.name}
                  </option>
                ))}
              </Select>
            </div>

            <div className="space-y-1 lg:col-span-3">
              <Label htmlFor="iqc-chart-test">Xét nghiệm</Label>
              <Select
                id="iqc-chart-test"
                value={selectedTestOption?.key ?? ""}
                onChange={(e) => {
                  setSelectedTestKey(e.target.value);
                }}
                disabled={testOptions.length === 0}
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

            <div className="space-y-1 lg:col-span-2">
              <span
                id="iqc-chart-level-label"
                className="block text-xs font-medium leading-none text-foreground"
              >
                Mức QC
              </span>
              <div
                role="group"
                aria-labelledby="iqc-chart-level-label"
                className="flex h-9 items-center gap-1 rounded-md border border-input bg-background p-1"
              >
                {([1, 2, 3] as const).map((lvl) => {
                  const enabled = availableLevels.includes(lvl);
                  const active = levelNo === lvl && enabled;
                  return (
                    <button
                      key={lvl}
                      type="button"
                      aria-pressed={active}
                      disabled={!enabled}
                      onClick={() => setLevelNo(lvl)}
                      className={cn(
                        "flex-1 rounded py-1 text-xs font-semibold tabular-nums transition-colors disabled:cursor-not-allowed disabled:opacity-40",
                        active
                          ? "bg-primary text-primary-foreground"
                          : "text-muted-foreground hover:bg-card hover:text-foreground",
                      )}
                    >
                      L{lvl}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="space-y-1 lg:col-span-4">
              <Label htmlFor="iqc-chart-lot">Lô QC</Label>
              <Select
                id="iqc-chart-lot"
                value={lotFilter}
                onChange={(e) => setLotFilter(e.target.value)}
                disabled={chainsForLevel.length === 0}
              >
                {chainsForLevel.length > 1 ? (
                  <option value="__ALL__">
                    Tất cả lô ({chainsForLevel.length} lô)
                  </option>
                ) : null}
                {chainsForLevel.map((c) => (
                  <option key={c.id} value={c.qc_lot_id}>
                    {c.lot_number}
                  </option>
                ))}
              </Select>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:col-span-2 sm:grid-cols-2 lg:col-span-6">
              <div className="min-w-0 space-y-1">
                <Label htmlFor="iqc-chart-from">Từ ngày</Label>
                <Input
                  id="iqc-chart-from"
                  type="date"
                  max={todayVn}
                  value={fromDate}
                  onChange={(e) => {
                    if (e.target.value) setFromDate(e.target.value);
                  }}
                  className="text-xs tabular-nums"
                />
              </div>
              <div className="min-w-0 space-y-1">
                <Label htmlFor="iqc-chart-to">Đến ngày</Label>
                <Input
                  id="iqc-chart-to"
                  type="date"
                  max={todayVn}
                  value={toDate}
                  onChange={(e) => {
                    if (e.target.value) setToDate(e.target.value);
                  }}
                  className="text-xs tabular-nums"
                />
              </div>
            </div>
          </div>

          {dateRangeInvalid ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                Ngày bắt đầu không được lớn hơn ngày kết thúc.
              </AlertDescription>
            </Alert>
          ) : null}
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
              className="h-7 text-xs"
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
          <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
          <span>Đang tải danh sách chuỗi biểu đồ…</span>
        </div>
      ) : modeChains.length === 0 ? (
        <Card>
          <CardContent className="flex flex-col items-center justify-center gap-2 py-10 text-center">
            <Layers className="size-8 text-muted-foreground/60" aria-hidden="true" />
            <p className="text-sm font-semibold text-foreground">
              {chartMode === "lj"
                ? "Chưa có chuỗi xét nghiệm Định lượng (Levey-Jennings) đang hoạt động"
                : "Chưa có chuỗi xét nghiệm Bán định lượng / Định tính (Step Chart) đang hoạt động"}
            </p>
            <p className="max-w-md text-xs text-muted-foreground">
              Bạn có thể chuyển sang chế độ biểu đồ còn lại hoặc cấu hình thêm chuỗi
              nội kiểm trong Danh mục XN &amp; Lô QC.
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
          {/* Dải chỉ số tóm tắt + Mốc hiện hành (xử lý gọn TEa = null) */}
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
              <div className="mt-0.5 text-base font-bold tabular-nums text-success">
                {stats.passPct !== null ? `${stats.passPct}%` : "—"}
              </div>
            </div>
            <div className="rounded-md border border-border bg-card px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Cảnh báo / Từ chối</div>
              <div className="mt-0.5 flex items-baseline gap-1.5 text-base font-bold tabular-nums">
                <span className="text-amber-700">{stats.warn}</span>
                <span className="text-xs font-normal text-muted-foreground">/</span>
                <span className="text-destructive">{stats.reject}</span>
              </div>
            </div>
            <div className="rounded-md border border-border bg-card px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Loại trừ (/!\)</div>
              <div className="mt-0.5 text-base font-bold tabular-nums text-amber-800">
                {stats.excluded}
              </div>
            </div>
            <div className="col-span-2 rounded-md border border-border bg-card px-3 py-2">
              <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
                <span>
                  {chartMode === "lj" ? "Mốc mục tiêu hiện hành" : "Đích Step Chart hiện hành"}
                </span>
                {allTargets.length > 1 ? (
                  <Badge variant="super" className="px-1.5 py-0 text-[10px]">
                    {allTargets.length} mốc
                  </Badge>
                ) : null}
              </div>
              {latestTarget ? (
                chartMode === "lj" ? (
                  <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs tabular-nums text-foreground">
                    <span>
                      Mean:{" "}
                      <strong>{formatNumCompact(latestTarget.target_mean, 2)}</strong>
                    </span>
                    <span>
                      SD:{" "}
                      <strong>{formatNumCompact(latestTarget.target_sd, 3)}</strong>
                    </span>
                    <span
                      title={
                        latestTarget.tea_percent === null
                          ? "Mốc mục tiêu lịch sử chưa có snapshot TEa%"
                          : `TEa = ${latestTarget.tea_percent}%`
                      }
                    >
                      TEa:{" "}
                      <strong>{formatTeaCompact(latestTarget.tea_percent)}</strong>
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
                <div className="mt-0.5 text-xs text-amber-800">Chưa có mục tiêu</div>
              )}
            </div>
          </div>

          {/* Khung Biểu đồ chính */}
          <Card className="min-w-0">
            <CardHeader className="border-b border-border px-4 py-3">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                  <CardTitle className="flex flex-wrap items-center gap-2 text-sm sm:text-base">
                    <span>
                      {primaryChain.test_code} — {primaryChain.test_name}
                    </span>
                    <Badge variant="default" className="font-mono">
                      Mức {primaryChain.level_no}
                    </Badge>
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
                      {lotFilter === "__ALL__" && activeChartChains.length > 1
                        ? `${activeChartChains.length} lô QC (${
                            activeChartChains.every((c) => c.reset_on_lot_change)
                              ? "tách đường khi đổi lô"
                              : activeChartChains.every((c) => !c.reset_on_lot_change)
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

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    setExtraPagesByChain({});
                    void queryClient.invalidateQueries({
                      queryKey: ["mod003-iqc", "chart"],
                    });
                  }}
                  disabled={chartLoading}
                  className="h-8 text-xs"
                >
                  <RefreshCw
                    className={cn("size-3.5", chartLoading && "animate-spin")}
                    aria-hidden="true"
                  />
                  Tải lại
                </Button>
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
                  <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
                  <span>Đang dựng biểu đồ nội kiểm…</span>
                </div>
              ) : (
                <>
                  <IqcChartsCanvas
                    chartMode={chartMode}
                    ljScale={ljScale}
                    title={`${primaryChain.test_code} L${primaryChain.level_no}`}
                    unit={primaryChain.unit}
                    points={plottedPoints}
                    fallbackTarget={latestTarget}
                    onSelectPoint={openPointDrawer}
                  />

                  {/* Chú giải ký hiệu trực quan */}
                  <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-2.5 text-[11px] text-muted-foreground">
                    <div className="flex flex-wrap items-center gap-x-3.5 gap-y-1">
                      <span className="inline-flex items-center gap-1.5">
                        <span className="inline-block size-2.5 rounded-full bg-success" />
                        Đạt (PASS)
                      </span>
                      {chartMode === "lj" ? (
                        <span className="inline-flex items-center gap-1.5">
                          <span
                            aria-hidden="true"
                            className="inline-block h-0 w-0 border-x-[5px] border-b-[9px] border-x-transparent border-b-warning"
                          />
                          Cảnh báo (WARNING)
                        </span>
                      ) : null}
                      <span className="inline-flex items-center gap-1.5">
                        <span className="inline-block size-2.5 rotate-45 bg-destructive" />
                        Từ chối (REJECT)
                      </span>
                      <span className="inline-flex items-center gap-1.5 font-medium text-amber-800">
                        <AlertTriangle className="size-3.5" aria-hidden="true" />
                        Tam giác rỗng (/!\): Đã loại trừ
                      </span>
                      <span className="inline-flex items-center gap-1.5">
                        <span className="inline-block w-3 border-t-2 border-dashed border-super" />
                        Đổi mốc mục tiêu
                      </span>
                      {activeChartChains.length > 1 ? (
                        <span className="inline-flex items-center gap-1.5">
                          <span className="inline-block w-3 border-t-2 border-dashed border-primary" />
                          Đổi lô QC
                        </span>
                      ) : null}
                    </div>
                    {!simplified ? (
                      <span>
                        Nhấn vào từng điểm để mở ngăn ghi chú xử lý / liên kết SKPH.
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
                      >
                        {loadingMore ? (
                          <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                        ) : null}
                        Tải thêm điểm lịch sử
                      </Button>
                    </div>
                  ) : null}
                </>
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
                  aria-label="Danh sách điểm vi phạm, loại trừ hoặc có ghi chú trên biểu đồ"
                  className="clinical-table-wrap max-h-[300px]"
                >
                  <table className="clinical-table">
                    <thead>
                      <tr>
                        <th>Thời điểm</th>
                        <th>Lô QC</th>
                        <th className="num-col">Kết quả</th>
                        {chartMode === "lj" ? (
                          <th className="num-col">Z-score</th>
                        ) : null}
                        <th>Đánh giá / Luật</th>
                        <th>Loại trừ / Ghi chú</th>
                        <th>Người thực hiện</th>
                        {showAnomalyCapaCol ? <th>SKPH</th> : null}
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
                                className="rounded text-left hover:text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                              >
                                {formatDateTimeVn(pt.measured_at)}
                              </button>
                            </td>
                            <td className="font-mono text-xs">{item.lotNumber}</td>
                            <td className="num-col font-semibold">
                              {chartMode === "lj"
                                ? `${formatNumCompact(pt.value, 2)}${primaryChain.unit ? ` ${primaryChain.unit}` : ""}`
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
                                    <Lock className="size-3" aria-hidden="true" />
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
                                      className="inline-flex items-center gap-1 rounded border border-super/30 bg-super/10 px-2 py-0.5 font-mono text-[11px] font-semibold text-super hover:bg-super/15"
                                    >
                                      {linkedCapa.ticket_code ?? "Xem SKPH"}
                                      <ExternalLink className="size-3" aria-hidden="true" />
                                    </Link>
                                  ) : (
                                    <Badge variant="super" className="font-mono text-[11px]">
                                      {linkedCapa.ticket_code ?? "Đã liên kết"}
                                    </Badge>
                                  )
                                ) : !isViewer ? (
                                  <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    onClick={() => openPointDrawer(item)}
                                    className="h-7 px-2 text-[11px]"
                                  >
                                    Chi tiết
                                  </Button>
                                ) : (
                                  <span className="text-xs text-muted-foreground">—</span>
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
              ? { ...prev, point: { ...prev.point, corrective_note: correctiveNote } }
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
                    p.id === runId ? { ...p, corrective_note: correctiveNote } : p,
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
            [link.iqc_batch_id]: { id: link.id, ticket_code: link.ticket_code },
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
