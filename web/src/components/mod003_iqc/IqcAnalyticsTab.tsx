import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  AlertTriangle,
  BarChart3,
  Check,
  CheckCircle2,
  ClipboardCheck,
  Copy,
  Info,
  Loader2,
  Lock,
  LockOpen,
  RefreshCw,
  ShieldCheck,
  TrendingUp,
} from "lucide-react";

import {
  formatDateTimeVn,
  formatDateVn,
  shiftIsoDate,
} from "@/components/mod003_iqc/constants";
import type { IqcSharedSelection } from "@/components/mod003_iqc/IqcEntryTab";
import {
  IQC_DEPARTMENT_OPTIONS,
  MONTH_LOCK_STATUS_META,
  SIGMA_REASON_FALLBACK_LABELS,
  SIGMA_TIER_META,
  SNAPSHOT_STATUS_META,
  YOUDEN_ERROR_META,
  copyTextToClipboard,
  extractApiErrorMessage,
  formatDepartmentLabel,
  formatFiniteNumber,
  formatSignedFiniteNumber,
  shortHash,
  useVietnamToday,
} from "@/components/mod003_iqc/pkg2-constants";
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
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { apiClient } from "@/lib/api";
import type {
  ChainSigmaMetricsDto,
  MonthLockStatus,
  SigmaTier,
  YoudenPairingMode,
} from "@/lib/types";
import { cn } from "@/lib/utils";

const CusumChartCanvas = React.lazy(() =>
  import("@/components/mod003_iqc/IqcAnalyticsCharts").then((m) => ({
    default: m.CusumChartCanvas,
  })),
);
const YoudenChartCanvas = React.lazy(() =>
  import("@/components/mod003_iqc/IqcAnalyticsCharts").then((m) => ({
    default: m.YoudenChartCanvas,
  })),
);
const OpSpecsChartCanvas = React.lazy(() =>
  import("@/components/mod003_iqc/IqcAnalyticsCharts").then((m) => ({
    default: m.OpSpecsChartCanvas,
  })),
);

export interface IqcAnalyticsTabProps {
  isViewer: boolean;
  canManageIqc: boolean;
  canReopenLockedPeriod: boolean;
  simplified: boolean;
  initialSelection: IqcSharedSelection | null;
}

type AnalyticsChartKind = "cusum" | "youden" | "opspecs";
const CHART_TAB_ORDER: readonly AnalyticsChartKind[] = ["cusum", "youden", "opspecs"];
type WindowMode = "month" | "range";
const EMPTY_SIGMA_ITEMS: ChainSigmaMetricsDto[] = [];

function ChartSuspenseFallback() {
  return (
    <div
      className="flex min-h-[260px] items-center justify-center gap-2 rounded-md border border-border bg-background text-xs text-muted-foreground"
      role="status"
      aria-live="polite"
    >
      <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
      <span>Đang tải biểu đồ thống kê…</span>
    </div>
  );
}

export function IqcAnalyticsTab({
  isViewer,
  canManageIqc,
  canReopenLockedPeriod,
  simplified,
  initialSelection,
}: IqcAnalyticsTabProps) {
  const queryClient = useQueryClient();
  const baseId = React.useId();
  const todayVn = useVietnamToday();
  const defaultPeriodYm = todayVn.slice(0, 7);
  const chartTabRefs = React.useRef<Record<AnalyticsChartKind, HTMLButtonElement | null>>({
    cusum: null,
    youden: null,
    opspecs: null,
  });
  const copyTimerRef = React.useRef<number | null>(null);

  React.useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  // --- Bộ lọc Khu vực 1: Thống kê chuyên sâu ---
  const [windowMode, setWindowMode] = React.useState<WindowMode>("month");
  const [periodYm, setPeriodYm] = React.useState<string>(defaultPeriodYm);
  const [fromDate, setFromDate] = React.useState<string>(() =>
    shiftIsoDate(todayVn, -29),
  );
  const [toDate, setToDate] = React.useState<string>(todayVn);
  const [department, setDepartment] = React.useState<string>("");
  const [equipmentId, setEquipmentId] = React.useState<string>(
    initialSelection?.equipmentId ?? "",
  );
  const [testId, setTestId] = React.useState<string>(
    initialSelection?.testId ?? "",
  );
  const [qcLotId, setQcLotId] = React.useState<string>(
    initialSelection?.lotId ?? "",
  );

  // --- Trạng thái chọn biểu đồ chuyên sâu ---
  const [chartKind, setChartKind] = React.useState<AnalyticsChartKind>("cusum");

  const handleChartTabKeyDown = React.useCallback(
    (e: React.KeyboardEvent<HTMLDivElement>) => {
      const idx = CHART_TAB_ORDER.indexOf(chartKind);
      let nextIdx: number | null = null;
      if (e.key === "ArrowRight") nextIdx = (idx + 1) % CHART_TAB_ORDER.length;
      else if (e.key === "ArrowLeft")
        nextIdx = (idx - 1 + CHART_TAB_ORDER.length) % CHART_TAB_ORDER.length;
      else if (e.key === "Home") nextIdx = 0;
      else if (e.key === "End") nextIdx = CHART_TAB_ORDER.length - 1;
      if (nextIdx === null) return;
      e.preventDefault();
      const nextTab = CHART_TAB_ORDER[nextIdx];
      setChartKind(nextTab);
      chartTabRefs.current[nextTab]?.focus();
    },
    [chartKind],
  );
  const [selectedChainId, setSelectedChainId] = React.useState<string>("");
  const [cusumKInput, setCusumKInput] = React.useState<string>("0.5");
  const [cusumHInput, setCusumHInput] = React.useState<string>("2.7");
  const [youdenXId, setYoudenXId] = React.useState<string>("");
  const [youdenYId, setYoudenYId] = React.useState<string>("");
  const [youdenPairing, setYoudenPairing] =
    React.useState<YoudenPairingMode>("AUTO");
  const chartSectionRef = React.useRef<HTMLDivElement | null>(null);

  // --- Khu vực 2: Chốt sổ tháng bất biến ---
  const [lockPeriodYm, setLockPeriodYm] = React.useState<string>(defaultPeriodYm);
  const [lockDepartment, setLockDepartment] = React.useState<string>("");
  const [locksFilterYear, setLocksFilterYear] = React.useState<string>(
    () => defaultPeriodYm.slice(0, 4),
  );
  const [locksFilterStatus, setLocksFilterStatus] = React.useState<
    MonthLockStatus | ""
  >("");

  // Dialog states
  const [qaDialogOpen, setQaDialogOpen] = React.useState(false);
  const [qaNote, setQaNote] = React.useState("");
  const [lockDialogOpen, setLockDialogOpen] = React.useState(false);
  const [lockNote, setLockNote] = React.useState("");
  const [reopenDialogOpen, setReopenDialogOpen] = React.useState(false);
  const [reopenReason, setReopenReason] = React.useState("");
  const [reopenReasonTouched, setReopenReasonTouched] = React.useState(false);
  const [reopenTarget, setReopenTarget] = React.useState<{
    department: string;
    period_ym: string;
  } | null>(null);

  const [actionFeedback, setActionFeedback] = React.useState<{
    tone: "success" | "destructive";
    message: string;
  } | null>(null);
  const [copiedHashKey, setCopiedHashKey] = React.useState<string | null>(null);

  const dateWindowValid =
    windowMode === "month"
      ? /^\d{4}-\d{2}$/.test(periodYm)
      : /^\d{4}-\d{2}-\d{2}$/.test(fromDate) &&
        /^\d{4}-\d{2}-\d{2}$/.test(toDate) &&
        fromDate <= toDate;

  const dateQueryParams = React.useMemo(() => {
    if (windowMode === "month") {
      return { period_ym: periodYm };
    }
    return { from: fromDate, to: toDate };
  }, [windowMode, periodYm, fromDate, toDate]);

  // Danh mục chuỗi nền phục vụ lọc Máy / Xét nghiệm / Lô
  const chainsCatalogQuery = useQuery({
    queryKey: ["iqc-catalog-chains-analytics"],
    queryFn: () => apiClient.listIqcChains({ is_active: true }),
    staleTime: 60_000,
  });

  // Truy vấn tổng Six Sigma (không lọc department để lấy đủ danh sách khoa đang có dữ liệu nếu cần)
  const sixSigmaQuery = useQuery({
    queryKey: [
      "iqc-analytics-six-sigma",
      dateQueryParams,
      department,
      equipmentId,
      testId,
      qcLotId,
    ],
    queryFn: () =>
      apiClient.getIqcSixSigma({
        ...dateQueryParams,
        department: department || undefined,
        equipment_id: equipmentId || undefined,
        test_id: testId || undefined,
        qc_lot_id: qcLotId || undefined,
      }),
    enabled: dateWindowValid,
  });

  const sigmaItems = sixSigmaQuery.data?.items ?? EMPTY_SIGMA_ITEMS;

  // Danh sách bộ lọc động rút từ chuỗi IQC & kết quả Six Sigma
  const departmentOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const d of IQC_DEPARTMENT_OPTIONS) {
      map.set(d.value, d.label);
    }
    for (const item of sigmaItems) {
      if (item.department && !map.has(item.department)) {
        map.set(item.department, formatDepartmentLabel(item.department));
      }
    }
    return Array.from(map.entries()).map(([value, label]) => ({ value, label }));
  }, [sigmaItems]);

  const equipmentOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const c of chainsCatalogQuery.data ?? []) {
      map.set(c.equipment_id, c.equipment_name);
    }
    for (const item of sigmaItems) {
      map.set(item.equipment_id, item.equipment_name);
    }
    return Array.from(map.entries())
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, "vi"));
  }, [chainsCatalogQuery.data, sigmaItems]);

  const testOptions = React.useMemo(() => {
    const map = new Map<string, { code: string; name: string }>();
    for (const c of chainsCatalogQuery.data ?? []) {
      if (equipmentId && c.equipment_id !== equipmentId) continue;
      map.set(c.test_id, { code: c.test_code, name: c.test_name });
    }
    for (const item of sigmaItems) {
      if (equipmentId && item.equipment_id !== equipmentId) continue;
      map.set(item.test_id, { code: item.test_code, name: item.test_name });
    }
    return Array.from(map.entries())
      .map(([id, meta]) => ({ id, ...meta }))
      .sort((a, b) => a.code.localeCompare(b.code, "vi"));
  }, [chainsCatalogQuery.data, sigmaItems, equipmentId]);

  const lotOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const c of chainsCatalogQuery.data ?? []) {
      if (equipmentId && c.equipment_id !== equipmentId) continue;
      if (testId && c.test_id !== testId) continue;
      map.set(c.qc_lot_id, c.lot_number);
    }
    for (const item of sigmaItems) {
      if (equipmentId && item.equipment_id !== equipmentId) continue;
      if (testId && item.test_id !== testId) continue;
      map.set(item.qc_lot_id, item.lot_number);
    }
    return Array.from(map.entries())
      .map(([id, lotNumber]) => ({ id, lotNumber }))
      .sort((a, b) => a.lotNumber.localeCompare(b.lotNumber, "vi"));
  }, [chainsCatalogQuery.data, sigmaItems, equipmentId, testId]);

  // Danh sách chuỗi định lượng hợp lệ cho CUSUM / Youden / OPSpecs
  const quantChains = React.useMemo(
    () => sigmaItems.filter((item) => item.data_type === "QUANT"),
    [sigmaItems],
  );

  // Tự động chọn khoa mặc định cho Chốt sổ tháng sau khi tải xong dữ liệu Six Sigma
  React.useEffect(() => {
    if (lockDepartment || sixSigmaQuery.isLoading) return;
    const firstDept = sigmaItems[0]?.department;
    setLockDepartment(firstDept || "BIOCHEMISTRY");
  }, [lockDepartment, sigmaItems, sixSigmaQuery.isLoading]);

  // Đồng bộ chuỗi mặc định cho CUSUM / OPSpecs
  React.useEffect(() => {
    if (quantChains.length === 0) {
      setSelectedChainId("");
      return;
    }
    const stillExists = quantChains.some((c) => c.chain_id === selectedChainId);
    if (!stillExists) {
      const best =
        quantChains.find((c) => c.n >= 2) ?? quantChains[0];
      setSelectedChainId(best.chain_id);
    }
  }, [quantChains, selectedChainId]);

  // Các cặp chuỗi cùng xét nghiệm phục vụ Youden Plot
  const youdenSiblingCandidates = React.useMemo(() => {
    const xChain = quantChains.find((c) => c.chain_id === youdenXId);
    if (!xChain) return [];
    return quantChains.filter(
      (c) => c.test_id === xChain.test_id && c.chain_id !== xChain.chain_id,
    );
  }, [quantChains, youdenXId]);

  // Tự chọn cặp Youden mặc định (2 mức cùng xét nghiệm)
  React.useEffect(() => {
    const byTest = new Map<string, ChainSigmaMetricsDto[]>();
    for (const c of quantChains) {
      const list = byTest.get(c.test_id) ?? [];
      list.push(c);
      byTest.set(c.test_id, list);
    }
    const xStillValid = quantChains.some((c) => c.chain_id === youdenXId);
    const yStillValid =
      xStillValid &&
      youdenSiblingCandidates.some((c) => c.chain_id === youdenYId);

    // Nếu người dùng đã chọn 1 chuỗi X hợp lệ nhưng XN đó chỉ có 1 mức (không có chuỗi Y cùng XN),
    // giữ nguyên lựa chọn X thay vì tự nhảy về cặp khác.
    if (xStillValid && (yStillValid || youdenSiblingCandidates.length === 0)) {
      if (!yStillValid && youdenYId !== "") setYoudenYId("");
      return;
    }
    if (xStillValid && !yStillValid && youdenSiblingCandidates.length > 0) {
      setYoudenYId(youdenSiblingCandidates[0].chain_id);
      return;
    }

    const candidatePairs: [ChainSigmaMetricsDto, ChainSigmaMetricsDto][] = [];
    for (const list of byTest.values()) {
      if (list.length >= 2) {
        const sorted = [...list].sort((a, b) => a.level_no - b.level_no);
        for (let i = 0; i < sorted.length; i++) {
          for (let j = i + 1; j < sorted.length; j++) {
            if (sorted[i].level_no !== sorted[j].level_no) {
              candidatePairs.push([sorted[i], sorted[j]]);
            }
          }
        }
        if (candidatePairs.length === 0) {
          candidatePairs.push([sorted[0], sorted[1]]);
        }
      }
    }

    const bestPair =
      candidatePairs.find(([a, b]) => a.n > 0 && b.n > 0) ??
      candidatePairs.find(([a, b]) => a.n > 0 || b.n > 0) ??
      candidatePairs[0];

    if (bestPair) {
      setYoudenXId(bestPair[0].chain_id);
      setYoudenYId(bestPair[1].chain_id);
      return;
    }
    setYoudenXId(quantChains[0]?.chain_id ?? "");
    setYoudenYId("");
  }, [quantChains, youdenXId, youdenYId, youdenSiblingCandidates]);

  // Parse k & h an toàn (tránh "" chuyển thành 0)
  const kTrimmed = cusumKInput.trim();
  const hTrimmed = cusumHInput.trim();
  const parsedK = kTrimmed.length > 0 ? Number(kTrimmed.replace(",", ".")) : Number.NaN;
  const parsedH = hTrimmed.length > 0 ? Number(hTrimmed.replace(",", ".")) : Number.NaN;
  const cusumKValid = Number.isFinite(parsedK) && parsedK >= 0 && parsedK <= 10;
  const cusumHValid = Number.isFinite(parsedH) && parsedH > 0 && parsedH <= 50;
  const cusumParamsValid = cusumKValid && cusumHValid;

  const cusumQuery = useQuery({
    queryKey: [
      "iqc-analytics-cusum",
      selectedChainId,
      dateQueryParams,
      parsedK,
      parsedH,
    ],
    queryFn: () =>
      apiClient.getIqcCusum({
        chain_id: selectedChainId,
        ...dateQueryParams,
        k: parsedK,
        h: parsedH,
      }),
    enabled:
      chartKind === "cusum" &&
      Boolean(selectedChainId) &&
      dateWindowValid &&
      cusumParamsValid,
  });

  const youdenQuery = useQuery({
    queryKey: [
      "iqc-analytics-youden",
      youdenXId,
      youdenYId,
      dateQueryParams,
      youdenPairing,
    ],
    queryFn: () =>
      apiClient.getIqcYouden({
        chain_x_id: youdenXId,
        chain_y_id: youdenYId,
        ...dateQueryParams,
        pairing: youdenPairing,
      }),
    enabled:
      chartKind === "youden" &&
      Boolean(youdenXId) &&
      Boolean(youdenYId) &&
      youdenXId !== youdenYId &&
      dateWindowValid,
  });

  const opSpecsQuery = useQuery({
    queryKey: ["iqc-analytics-opspecs", selectedChainId, dateQueryParams],
    queryFn: () =>
      apiClient.getIqcOpSpecs({
        chain_id: selectedChainId,
        ...dateQueryParams,
      }),
    enabled:
      chartKind === "opspecs" && Boolean(selectedChainId) && dateWindowValid,
  });

  // --- Khu vực 2: Queries & Mutations Chốt sổ tháng ---
  const monthPreviewQuery = useQuery({
    queryKey: ["iqc-month-preview", lockDepartment, lockPeriodYm],
    queryFn: () =>
      apiClient.getIqcMonthPreview({
        department: lockDepartment,
        period_ym: lockPeriodYm,
      }),
    enabled: Boolean(lockDepartment) && /^\d{4}-\d{2}$/.test(lockPeriodYm),
  });

  const parsedFilterYear = Number.parseInt(locksFilterYear, 10);
  const filterYearValid =
    Number.isFinite(parsedFilterYear) &&
    parsedFilterYear >= 2000 &&
    parsedFilterYear <= 2100;
  const monthLocksQuery = useQuery({
    queryKey: ["iqc-month-locks", filterYearValid ? parsedFilterYear : null, locksFilterStatus],
    queryFn: () =>
      apiClient.listIqcMonthLocks({
        year: filterYearValid ? parsedFilterYear : undefined,
        status: locksFilterStatus || undefined,
        limit: 100,
      }),
  });

  const invalidateMonthlyData = () => {
    void queryClient.invalidateQueries({ queryKey: ["iqc-month-preview"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-month-locks"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-qual-locked-months"] });
    void queryClient.invalidateQueries({ queryKey: ["mod003-iqc"] });
  };

  const qaCheckMutation = useMutation({
    mutationFn: () =>
      apiClient.qaCheckIqcMonth({
        department: lockDepartment,
        period_ym: lockPeriodYm,
        note: qaNote.trim() || undefined,
      }),
    onSuccess: (res) => {
      setQaDialogOpen(false);
      setQaNote("");
      setActionFeedback({
        tone: "success",
        message: `Đã ghi nhận QA rà soát kỳ ${res.lock_record.period_ym} (${formatDepartmentLabel(res.lock_record.department)}) cho ${res.snapshots_count} chuỗi.`,
      });
      invalidateMonthlyData();
    },
  });

  const lockMonthMutation = useMutation({
    mutationFn: () =>
      apiClient.lockIqcMonth({
        department: lockDepartment,
        period_ym: lockPeriodYm,
        lock_note: lockNote.trim() || undefined,
      }),
    onSuccess: (res) => {
      setLockDialogOpen(false);
      setLockNote("");
      setActionFeedback({
        tone: "success",
        message: `Đã chốt sổ bất biến kỳ ${res.lock_record.period_ym} (${formatDepartmentLabel(res.lock_record.department)}): khóa ${res.affected_runs_count} lượt chạy, mã băm SHA-256 ${shortHash(res.lock_record.integrity_hash)}.`,
      });
      invalidateMonthlyData();
    },
  });

  const reopenMonthMutation = useMutation({
    mutationFn: () => {
      const target = reopenTarget ?? {
        department: lockDepartment,
        period_ym: lockPeriodYm,
      };
      return apiClient.reopenIqcMonth({
        department: target.department,
        period_ym: target.period_ym,
        reason: reopenReason.trim(),
      });
    },
    onSuccess: (res) => {
      setReopenDialogOpen(false);
      setReopenReason("");
      setReopenReasonTouched(false);
      setReopenTarget(null);
      setActionFeedback({
        tone: "success",
        message: `Đã mở lại kỳ ${res.lock_record.period_ym} (${formatDepartmentLabel(res.lock_record.department)}). Vết kiểm toán rủi ro cao đã được ghi nhận.`,
      });
      invalidateMonthlyData();
    },
  });

  const handleInspectChainCharts = (item: ChainSigmaMetricsDto) => {
    setSelectedChainId(item.chain_id);
    const sibling = quantChains.find(
      (c) => c.test_id === item.test_id && c.chain_id !== item.chain_id,
    );
    if (sibling) {
      setYoudenXId(item.chain_id);
      setYoudenYId(sibling.chain_id);
    }
    chartSectionRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  const handleCopyHash = async (key: string, hash: string) => {
    const ok = await copyTextToClipboard(hash);
    if (ok) {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
      setCopiedHashKey(key);
      copyTimerRef.current = window.setTimeout(() => {
        setCopiedHashKey((cur) => (cur === key ? null : cur));
        copyTimerRef.current = null;
      }, 2000);
    }
  };

  const openReopenModal = (dept: string, ym: string) => {
    reopenMonthMutation.reset();
    setReopenTarget({ department: dept, period_ym: ym });
    setReopenReason("");
    setReopenReasonTouched(false);
    setReopenDialogOpen(true);
  };

  const closeQaDialog = () => {
    qaCheckMutation.reset();
    setQaDialogOpen(false);
  };

  const closeLockDialog = () => {
    lockMonthMutation.reset();
    setLockDialogOpen(false);
  };

  const closeReopenDialog = () => {
    reopenMonthMutation.reset();
    setReopenDialogOpen(false);
  };

  const summary = sixSigmaQuery.data?.summary;
  const preview = monthPreviewQuery.data;
  const lockStatus = preview?.lock_status ?? "OPEN";
  const pendingStaging = preview?.summary.pending_staging_count ?? 0;
  const unresolvedReject = preview?.summary.unresolved_reject_count ?? 0;
  const draftQual = preview?.summary.draft_qualitative_count ?? 0;
  const reopenReasonError =
    reopenReasonTouched && reopenReason.trim().length < 5
      ? "Lý do mở lại kỳ cần tối thiểu 5 ký tự (không chứa thông tin bệnh nhân)."
      : null;

  return (
    <div className="min-w-0 space-y-5">
      {actionFeedback ? (
        <Alert variant={actionFeedback.tone}>
          {actionFeedback.tone === "success" ? (
            <CheckCircle2 className="size-4" aria-hidden="true" />
          ) : (
            <AlertCircle className="size-4" aria-hidden="true" />
          )}
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
            <span>{actionFeedback.message}</span>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 px-2 text-xs"
              onClick={() => setActionFeedback(null)}
            >
              Đóng
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {/* ================================================================= */}
      {/* KHU VỰC 1: THỐNG KÊ CHUYÊN SÂU (SIX SIGMA, CUSUM, YOUDEN, OPSPECS) */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex items-center gap-2 text-base">
                <TrendingUp className="size-4 text-primary" aria-hidden="true" />
                Thống kê năng lực quá trình (Six Sigma, CUSUM, Youden &amp; OPSpecs)
              </CardTitle>
              <CardDescription>
                Tự động loại trừ điểm bị loại trừ và điểm chờ duyệt; áp dụng cho các chuỗi
                nội kiểm định lượng theo chuẩn CLSI C24.
              </CardDescription>
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => {
                void sixSigmaQuery.refetch();
                if (chartKind === "cusum") void cusumQuery.refetch();
                if (chartKind === "youden") void youdenQuery.refetch();
                if (chartKind === "opspecs") void opSpecsQuery.refetch();
              }}
              disabled={sixSigmaQuery.isFetching}
            >
              <RefreshCw
                className={cn("size-3.5", sixSigmaQuery.isFetching && "animate-spin")}
                aria-hidden="true"
              />
              <span>Làm mới</span>
            </Button>
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          {/* Thanh bộ lọc Máy · Xét nghiệm · Lô · Khoảng thời gian */}
          <search aria-label="Bộ lọc thống kê nội kiểm chuyên sâu">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-6">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-win-mode`} className="text-xs">
                  Chế độ thời gian
                </Label>
                <Select
                  id={`${baseId}-win-mode`}
                  value={windowMode}
                  onChange={(e) => setWindowMode(e.target.value as WindowMode)}
                >
                  <option value="month">Theo kỳ tháng (YYYY-MM)</option>
                  <option value="range">Khoảng ngày (Từ – Đến)</option>
                </Select>
              </div>

              {windowMode === "month" ? (
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-period`} className="text-xs">
                    Kỳ tháng
                  </Label>
                  <Input
                    id={`${baseId}-period`}
                    type="month"
                    value={periodYm}
                    onChange={(e) => {
                      const val = e.target.value;
                      setPeriodYm(val);
                      if (/^\d{4}-\d{2}$/.test(val)) {
                        setLockPeriodYm(val);
                      }
                    }}
                  />
                </div>
              ) : (
                <>
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-from`} className="text-xs">
                      Từ ngày
                    </Label>
                    <Input
                      id={`${baseId}-from`}
                      type="date"
                      value={fromDate}
                      max={toDate || todayVn}
                      onChange={(e) => setFromDate(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-to`} className="text-xs">
                      Đến ngày
                    </Label>
                    <Input
                      id={`${baseId}-to`}
                      type="date"
                      value={toDate}
                      min={fromDate}
                      max={todayVn}
                      onChange={(e) => setToDate(e.target.value)}
                    />
                  </div>
                </>
              )}

              <div className="space-y-1">
                <Label htmlFor={`${baseId}-dept`} className="text-xs">
                  Khoa / Bộ phận
                </Label>
                <Select
                  id={`${baseId}-dept`}
                  value={department}
                  onChange={(e) => setDepartment(e.target.value)}
                >
                  <option value="">Tất cả khoa</option>
                  {departmentOptions.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="space-y-1">
                <Label htmlFor={`${baseId}-eq`} className="text-xs">
                  Máy xét nghiệm
                </Label>
                <Select
                  id={`${baseId}-eq`}
                  value={equipmentId}
                  onChange={(e) => {
                    setEquipmentId(e.target.value);
                    setTestId("");
                    setQcLotId("");
                  }}
                >
                  <option value="">Tất cả máy</option>
                  {equipmentOptions.map((eq) => (
                    <option key={eq.id} value={eq.id}>
                      {eq.name}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="space-y-1">
                <Label htmlFor={`${baseId}-test`} className="text-xs">
                  Xét nghiệm
                </Label>
                <Select
                  id={`${baseId}-test`}
                  value={testId}
                  onChange={(e) => {
                    setTestId(e.target.value);
                    setQcLotId("");
                  }}
                >
                  <option value="">Tất cả xét nghiệm</option>
                  {testOptions.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.code} — {t.name}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="space-y-1">
                <Label htmlFor={`${baseId}-lot`} className="text-xs">
                  Lô QC
                </Label>
                <Select
                  id={`${baseId}-lot`}
                  value={qcLotId}
                  onChange={(e) => setQcLotId(e.target.value)}
                >
                  <option value="">Tất cả lô QC</option>
                  {lotOptions.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.lotNumber}
                    </option>
                  ))}
                </Select>
              </div>
            </div>
          </search>

          {!dateWindowValid ? (
            <Alert variant="warning">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertDescription>
                Khoảng thời gian chưa hợp lệ (ngày bắt đầu phải nhỏ hơn hoặc bằng ngày kết thúc).
              </AlertDescription>
            </Alert>
          ) : null}

          {sixSigmaQuery.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  sixSigmaQuery.error,
                  "Không thể tải dữ liệu Six Sigma.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Thẻ tóm tắt phân hạng Six Sigma */}
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6">
            <div className="rounded-md border border-border bg-background px-3 py-2.5">
              <div className="text-[11px] font-medium text-muted-foreground">
                Tổng chuỗi ĐL
              </div>
              <div className="mt-1 text-lg font-bold tabular-nums text-foreground">
                {summary?.total_chains ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2.5">
              <div className="text-[11px] font-medium text-muted-foreground">
                World-class (≥6σ)
              </div>
              <div className="mt-1 text-lg font-bold tabular-nums text-success">
                {summary?.world_class ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2.5">
              <div className="text-[11px] font-medium text-muted-foreground">
                Xuất sắc / Tốt (4–6σ)
              </div>
              <div className="mt-1 text-lg font-bold tabular-nums text-primary">
                {(summary?.excellent ?? 0) + (summary?.good ?? 0)}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2.5">
              <div className="text-[11px] font-medium text-muted-foreground">
                Cận biên (3–4σ)
              </div>
              <div className="mt-1 text-lg font-bold tabular-nums text-amber-700">
                {summary?.marginal ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2.5">
              <div className="text-[11px] font-medium text-muted-foreground">
                Không đạt (&lt;3σ)
              </div>
              <div className="mt-1 text-lg font-bold tabular-nums text-destructive">
                {summary?.unacceptable ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2.5">
              <div className="text-[11px] font-medium text-muted-foreground">
                Chưa tính được
              </div>
              <div className="mt-1 text-lg font-bold tabular-nums text-muted-foreground">
                {summary?.uncomputable ?? 0}
              </div>
            </div>
          </div>

          {/* Bảng Six Sigma chi tiết */}
          <div className="space-y-1.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2
                id={`${baseId}-sigma-heading`}
                className="text-sm font-semibold text-foreground"
              >
                Bảng chỉ số Six Sigma &amp; Khuyến nghị quy tắc Westgard
              </h2>
              {sixSigmaQuery.data ? (
                <span className="text-xs text-muted-foreground tabular-nums">
                  Kỳ thống kê: {formatDateVn(sixSigmaQuery.data.from)} –{" "}
                  {formatDateVn(sixSigmaQuery.data.to)}
                </span>
              ) : null}
            </div>

            <div
              tabIndex={0}
              role="region"
              aria-labelledby={`${baseId}-sigma-heading`}
              className="clinical-table-wrap max-h-[420px]"
            >
              <table className="clinical-table">
                <caption className="sr-only">
                  Bảng chỉ số Six Sigma, CV%, Bias%, TEa% và luật Westgard khuyến nghị theo từng chuỗi IQC
                </caption>
                <thead>
                  <tr>
                    <th scope="col">Chuỗi IQC (Máy · XN · Mức · Lô)</th>
                    <th scope="col" className="num-col">
                      n
                    </th>
                    <th scope="col" className="num-col">
                      CV%
                    </th>
                    <th scope="col" className="num-col">
                      |Bias%|
                    </th>
                    <th scope="col" className="num-col">
                      TEa%
                    </th>
                    <th scope="col" className="num-col">
                      Sigma (σ)
                    </th>
                    <th scope="col">Phân hạng / Lý do</th>
                    <th scope="col">Khuyến nghị Westgard</th>
                    <th scope="col">Biểu đồ</th>
                  </tr>
                </thead>
                <tbody>
                  {sixSigmaQuery.isLoading ? (
                    <tr>
                      <td colSpan={9} className="py-8 text-center text-muted-foreground">
                        <span className="inline-flex items-center gap-2">
                          <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                          Đang tính toán chỉ số Six Sigma…
                        </span>
                      </td>
                    </tr>
                  ) : sigmaItems.length === 0 ? (
                    <tr>
                      <td colSpan={9} className="py-8 text-center text-muted-foreground">
                        Không có chuỗi định lượng nào khớp bộ lọc hiện tại.
                      </td>
                    </tr>
                  ) : (
                    sigmaItems.map((item) => {
                      const tierMeta = item.sigma_tier
                        ? SIGMA_TIER_META[item.sigma_tier as SigmaTier]
                        : null;
                      const absBias =
                        typeof item.bias_percent === "number" &&
                        Number.isFinite(item.bias_percent)
                          ? Math.abs(item.bias_percent)
                          : null;
                      const reasonText =
                        item.sigma_reason_message ??
                        (item.sigma_reason
                          ? SIGMA_REASON_FALLBACK_LABELS[item.sigma_reason] ??
                            item.sigma_reason
                          : null);
                      const isSelected = item.chain_id === selectedChainId;

                      return (
                        <tr
                          key={item.chain_id}
                          className={cn(isSelected && "bg-accent/50")}
                        >
                          <th scope="row" className="min-w-[210px]">
                            <div className="font-medium text-foreground">
                              {item.test_code} · Mức {item.level_no}
                              <span className="ml-1.5 font-normal text-muted-foreground">
                                ({item.lot_number})
                              </span>
                            </div>
                            <div className="text-[11px] text-muted-foreground">
                              {item.equipment_name} ·{" "}
                              {formatDepartmentLabel(item.department)}
                              {item.unit ? ` · ${item.unit}` : ""}
                            </div>
                          </th>
                          <td className="num-col">
                            <div className="font-medium">{item.n}</div>
                            {item.low_n_warning && item.n >= 2 ? (
                              <div className="text-[10px] text-amber-700">
                                Tạm tính (&lt;20)
                              </div>
                            ) : null}
                            {item.n_excluded > 0 ? (
                              <div className="text-[10px] text-muted-foreground">
                                Loại {item.n_excluded}
                              </div>
                            ) : null}
                          </td>
                          <td className="num-col">
                            {formatFiniteNumber(item.cv_percent, 2, "%")}
                          </td>
                          <td className="num-col">
                            {formatFiniteNumber(absBias, 2, "%")}
                          </td>
                          <td className="num-col">
                            {formatFiniteNumber(item.tea_percent, 2, "%")}
                          </td>
                          <td className="num-col font-semibold">
                            {item.sigma !== null && Number.isFinite(item.sigma)
                              ? formatFiniteNumber(item.sigma, 2)
                              : "—"}
                          </td>
                          <td className="min-w-[180px]">
                            {item.sigma !== null && tierMeta ? (
                              <div className="flex flex-wrap items-center gap-1">
                                <Badge variant={tierMeta.variant}>
                                  {tierMeta.shortLabel}
                                </Badge>
                                {item.meets_tea === false ? (
                                  <Badge variant="destructive">Vượt TEa</Badge>
                                ) : null}
                              </div>
                            ) : (
                              <div className="space-y-0.5">
                                <Badge variant="secondary">Chưa tính được</Badge>
                                {reasonText ? (
                                  <p className="text-[11px] leading-snug text-muted-foreground">
                                    {reasonText}
                                  </p>
                                ) : null}
                              </div>
                            )}
                          </td>
                          <td className="min-w-[180px]">
                            {item.recommendation.rules.length > 0 ? (
                              <div className="space-y-0.5">
                                <div className="flex flex-wrap gap-1">
                                  {item.recommendation.rules.map((r) => (
                                    <Badge
                                      key={r}
                                      variant="outline"
                                      className="px-1.5 py-0 text-[10px]"
                                    >
                                      {r}
                                    </Badge>
                                  ))}
                                </div>
                                {item.recommendation.max_patient_samples_between_qc ? (
                                  <div className="text-[11px] text-muted-foreground tabular-nums">
                                    Tối đa{" "}
                                    {item.recommendation.max_patient_samples_between_qc}{" "}
                                    mẫu/lượt QC
                                  </div>
                                ) : null}
                              </div>
                            ) : item.recommendation.method_inadequate ? (
                              <span className="text-[11px] font-medium text-destructive">
                                Phương pháp không đạt — cần hiệu chuẩn / cải thiện
                              </span>
                            ) : (
                              <span className="text-[11px] text-muted-foreground">
                                Chưa đủ dữ liệu khuyến nghị
                              </span>
                            )}
                          </td>
                          <td>
                            <Button
                              type="button"
                              variant={isSelected ? "default" : "outline"}
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => handleInspectChainCharts(item)}
                              aria-label={`Xem biểu đồ CUSUM, Youden và OPSpecs cho ${item.test_code} mức ${item.level_no}`}
                            >
                              <BarChart3 className="size-3.5" aria-hidden="true" />
                              <span>Biểu đồ</span>
                            </Button>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </div>

          {/* Sub-panel Biểu đồ chuyên sâu: CUSUM | Youden Plot | OPSpecs */}
          <div
            ref={chartSectionRef}
            className="space-y-3 rounded-lg border border-border bg-background/60 p-3.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div
                role="tablist"
                aria-label="Chọn biểu đồ phân tích chuyên sâu"
                onKeyDown={handleChartTabKeyDown}
                className="tablist-scroll-fade inline-flex max-w-full gap-1 overflow-x-auto rounded-md border border-border bg-card p-1"
              >
                {(
                  [
                    { key: "cusum", label: "Biểu đồ CUSUM" },
                    { key: "youden", label: "Biểu đồ Youden Plot" },
                    { key: "opspecs", label: "Biểu đồ OPSpecs" },
                  ] as const
                ).map((t) => {
                  const selected = chartKind === t.key;
                  return (
                    <button
                      key={t.key}
                      ref={(el) => {
                        chartTabRefs.current[t.key] = el;
                      }}
                      id={`${baseId}-chart-tab-${t.key}`}
                      type="button"
                      role="tab"
                      tabIndex={selected ? 0 : -1}
                      aria-selected={selected}
                      onClick={() => setChartKind(t.key)}
                      className={cn(
                        "relative shrink-0 rounded px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring",
                        selected
                          ? "bg-primary text-primary-foreground after:absolute after:inset-x-2 after:bottom-0.5 after:border-b-2 after:border-primary-foreground"
                          : "text-muted-foreground hover:bg-muted hover:text-foreground",
                      )}
                    >
                      {t.label}
                    </button>
                  );
                })}
              </div>
              <span className="text-xs text-muted-foreground">
                Chọn 1 chuỗi trên bảng Six Sigma hoặc đổi trực tiếp bên dưới
              </span>
            </div>

            {/* Panel A: CUSUM */}
            {chartKind === "cusum" ? (
              <div
                id={`${baseId}-chart-panel-cusum`}
                role="tabpanel"
                aria-labelledby={`${baseId}-chart-tab-cusum`}
                className="space-y-3"
              >
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-4">
                  <div className="space-y-1 sm:col-span-2">
                    <Label htmlFor={`${baseId}-cusum-chain`} className="text-xs">
                      Chuỗi IQC định lượng
                    </Label>
                    <Select
                      id={`${baseId}-cusum-chain`}
                      value={selectedChainId}
                      onChange={(e) => setSelectedChainId(e.target.value)}
                    >
                      {quantChains.length === 0 ? (
                        <option value="">Chưa có chuỗi định lượng</option>
                      ) : null}
                      {quantChains.map((c) => (
                        <option key={c.chain_id} value={c.chain_id}>
                          {c.equipment_name} · {c.test_code} Mức {c.level_no} (
                          {c.lot_number}, n={c.n})
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-cusum-k`} className="text-xs">
                      Tham số độ lệch k (0–10)
                    </Label>
                    <Input
                      id={`${baseId}-cusum-k`}
                      type="number"
                      step="0.1"
                      min="0"
                      max="10"
                      value={cusumKInput}
                      aria-invalid={!cusumKValid}
                      aria-describedby={
                        !cusumParamsValid ? `${baseId}-cusum-param-err` : undefined
                      }
                      onChange={(e) => setCusumKInput(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-cusum-h`} className="text-xs">
                      Ngưỡng cảnh báo ±h (0.1–50)
                    </Label>
                    <Input
                      id={`${baseId}-cusum-h`}
                      type="number"
                      step="0.1"
                      min="0.1"
                      max="50"
                      value={cusumHInput}
                      aria-invalid={!cusumHValid}
                      aria-describedby={
                        !cusumParamsValid ? `${baseId}-cusum-param-err` : undefined
                      }
                      onChange={(e) => setCusumHInput(e.target.value)}
                    />
                  </div>
                </div>

                {!cusumParamsValid ? (
                  <Alert
                    id={`${baseId}-cusum-param-err`}
                    variant="warning"
                    role="alert"
                  >
                    <AlertTriangle className="size-4" aria-hidden="true" />
                    <AlertDescription>
                      Tham số CUSUM yêu cầu nhập k trong [0, 10] và h trong (0, 50].
                    </AlertDescription>
                  </Alert>
                ) : cusumQuery.isError ? (
                  <Alert variant="destructive">
                    <AlertCircle className="size-4" aria-hidden="true" />
                    <AlertDescription>
                      {extractApiErrorMessage(
                        cusumQuery.error,
                        "Không thể tải dữ liệu biểu đồ CUSUM.",
                      )}
                    </AlertDescription>
                  </Alert>
                ) : cusumQuery.isLoading ? (
                  <ChartSuspenseFallback />
                ) : cusumQuery.data ? (
                  <>
                    <div className="flex flex-wrap items-center gap-2 text-xs">
                      <Badge variant="outline" className="tabular-nums">
                        Tổng điểm: {cusumQuery.data.total_points}
                      </Badge>
                      <Badge
                        variant={
                          cusumQuery.data.pos_shift_count > 0
                            ? "destructive"
                            : "secondary"
                        }
                        className="tabular-nums"
                      >
                        Dịch chuyển dương (+h): {cusumQuery.data.pos_shift_count}
                      </Badge>
                      <Badge
                        variant={
                          cusumQuery.data.neg_shift_count > 0
                            ? "destructive"
                            : "secondary"
                        }
                        className="tabular-nums"
                      >
                        Dịch chuyển âm (-h): {cusumQuery.data.neg_shift_count}
                      </Badge>
                      <Badge variant="outline" className="tabular-nums">
                        Max S_H: {formatFiniteNumber(cusumQuery.data.max_s_h, 2)}
                      </Badge>
                      <Badge variant="outline" className="tabular-nums">
                        Max S_L: {formatFiniteNumber(cusumQuery.data.max_s_l, 2)}
                      </Badge>
                    </div>

                    {cusumQuery.data.points.length === 0 ? (
                      <div className="rounded-md border border-dashed border-border bg-card p-6 text-center text-xs text-muted-foreground">
                        Chuỗi này chưa có điểm đo định lượng có Z-score trong kỳ đã chọn.
                      </div>
                    ) : (
                      <>
                        <div className="rounded-md border border-border bg-card p-3">
                          <React.Suspense fallback={<ChartSuspenseFallback />}>
                            <CusumChartCanvas data={cusumQuery.data} />
                          </React.Suspense>
                        </div>

                        {/* Bảng số liệu ngữ nghĩa đi kèm biểu đồ CUSUM (WCAG 1.1.1) */}
                        <div
                          tabIndex={0}
                          role="region"
                          aria-label="Bảng dữ liệu chi tiết Tabular CUSUM"
                          className="clinical-table-wrap max-h-[260px]"
                        >
                          <table className="clinical-table">
                            <caption className="sr-only">
                              Chi tiết từng điểm Z-score, S_H, S_L và tín hiệu dịch chuyển CUSUM
                            </caption>
                            <thead>
                              <tr>
                                <th scope="col">Thời điểm</th>
                                <th scope="col" className="num-col">
                                  Giá trị đo
                                </th>
                                <th scope="col" className="num-col">
                                  Z-score
                                </th>
                                <th scope="col" className="num-col">
                                  S_H (+)
                                </th>
                                <th scope="col" className="num-col">
                                  S_L (-)
                                </th>
                                <th scope="col">Tín hiệu</th>
                              </tr>
                            </thead>
                            <tbody>
                              {cusumQuery.data.points.map((pt) => (
                                <tr key={pt.run_id}>
                                  <th scope="row" className="whitespace-nowrap tabular-nums">
                                    {formatDateTimeVn(pt.measured_at)}
                                  </th>
                                  <td className="num-col">
                                    {formatFiniteNumber(pt.value, 3)}
                                  </td>
                                  <td className="num-col">
                                    {formatSignedFiniteNumber(pt.z_score, 2)}
                                  </td>
                                  <td className="num-col">
                                    {formatFiniteNumber(pt.s_h, 3)}
                                  </td>
                                  <td className="num-col">
                                    {formatFiniteNumber(pt.s_l, 3)}
                                  </td>
                                  <td>
                                    {pt.signal === "CUSUM_POS_SHIFT" ? (
                                      <Badge variant="destructive">Vượt +h</Badge>
                                    ) : pt.signal === "CUSUM_NEG_SHIFT" ? (
                                      <Badge variant="destructive">Vượt -h</Badge>
                                    ) : pt.signal === "CUSUM_BOTH_SHIFT" ? (
                                      <Badge variant="destructive">Vượt ±h</Badge>
                                    ) : (
                                      <Badge variant="success">Ổn định</Badge>
                                    )}
                                  </td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      </>
                    )}
                  </>
                ) : (
                  <div className="rounded-md border border-dashed border-border bg-card p-6 text-center text-xs text-muted-foreground">
                    Chọn một chuỗi IQC định lượng để vẽ biểu đồ CUSUM.
                  </div>
                )}
              </div>
            ) : null}

            {/* Panel B: Youden Plot */}
            {chartKind === "youden" ? (
              <div
                id={`${baseId}-chart-panel-youden`}
                role="tabpanel"
                aria-labelledby={`${baseId}-chart-tab-youden`}
                className="space-y-3"
              >
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-youden-x`} className="text-xs">
                      Chuỗi trục X (ví dụ Mức 1)
                    </Label>
                    <Select
                      id={`${baseId}-youden-x`}
                      value={youdenXId}
                      onChange={(e) => {
                        const nextX = e.target.value;
                        setYoudenXId(nextX);
                        const xObj = quantChains.find((c) => c.chain_id === nextX);
                        const sibling = xObj
                          ? quantChains.find(
                              (c) =>
                                c.test_id === xObj.test_id &&
                                c.chain_id !== nextX,
                            )
                          : undefined;
                        setYoudenYId(sibling?.chain_id ?? "");
                      }}
                    >
                      {quantChains.length === 0 ? (
                        <option value="">Chưa có chuỗi định lượng</option>
                      ) : null}
                      {quantChains.map((c) => (
                        <option key={c.chain_id} value={c.chain_id}>
                          {c.equipment_name} · {c.test_code} Mức {c.level_no} (
                          {c.lot_number})
                        </option>
                      ))}
                    </Select>
                  </div>

                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-youden-y`} className="text-xs">
                      Chuỗi trục Y (cùng xét nghiệm)
                    </Label>
                    <Select
                      id={`${baseId}-youden-y`}
                      value={youdenYId}
                      onChange={(e) => setYoudenYId(e.target.value)}
                      disabled={youdenSiblingCandidates.length === 0}
                    >
                      {youdenSiblingCandidates.length === 0 ? (
                        <option value="">Không có mức thứ 2 cùng xét nghiệm</option>
                      ) : null}
                      {youdenSiblingCandidates.map((c) => (
                        <option key={c.chain_id} value={c.chain_id}>
                          {c.equipment_name} · {c.test_code} Mức {c.level_no} (
                          {c.lot_number})
                        </option>
                      ))}
                    </Select>
                  </div>

                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-youden-pair`} className="text-xs">
                      Chế độ ghép cặp
                    </Label>
                    <Select
                      id={`${baseId}-youden-pair`}
                      value={youdenPairing}
                      onChange={(e) =>
                        setYoudenPairing(e.target.value as YoudenPairingMode)
                      }
                    >
                      <option value="AUTO">Tự động (Ưu tiên cùng lượt, rồi cùng ngày)</option>
                      <option value="BATCH">Chỉ cùng lượt chạy (Batch)</option>
                      <option value="DAY">Ghép theo cùng ngày</option>
                    </Select>
                  </div>
                </div>

                {!youdenXId || !youdenYId ? (
                  <Alert>
                    <Info className="size-4" aria-hidden="true" />
                    <AlertDescription>
                      Biểu đồ Youden cần tối thiểu 2 chuỗi khác nhau của cùng một xét nghiệm
                      định lượng (ví dụ Mức 1 và Mức 2).
                    </AlertDescription>
                  </Alert>
                ) : youdenQuery.isError ? (
                  <Alert variant="destructive">
                    <AlertCircle className="size-4" aria-hidden="true" />
                    <AlertDescription>
                      {extractApiErrorMessage(
                        youdenQuery.error,
                        "Không thể tải dữ liệu biểu đồ Youden Plot.",
                      )}
                    </AlertDescription>
                  </Alert>
                ) : youdenQuery.isLoading ? (
                  <ChartSuspenseFallback />
                ) : youdenQuery.data ? (
                  <>
                    <div className="flex flex-wrap items-center gap-2 text-xs">
                      <Badge variant="outline" className="tabular-nums">
                        Số cặp ghép: {youdenQuery.data.summary.total_pairs}
                      </Badge>
                      <Badge variant="success" className="tabular-nums">
                        Trong ±2SD: {youdenQuery.data.summary.within_2sd_count}
                      </Badge>
                      {(() => {
                        const band2to3 = Math.max(
                          0,
                          youdenQuery.data.summary.within_3sd_count -
                            youdenQuery.data.summary.within_2sd_count,
                        );
                        return (
                          <Badge
                            variant={band2to3 > 0 ? "warning" : "secondary"}
                            className="tabular-nums"
                          >
                            Vùng cảnh báo (±2–3SD): {band2to3}
                          </Badge>
                        );
                      })()}
                      <Badge
                        variant={
                          youdenQuery.data.summary.outside_3sd_count > 0
                            ? "destructive"
                            : "secondary"
                        }
                        className="tabular-nums"
                      >
                        Ngoài ±3SD: {youdenQuery.data.summary.outside_3sd_count}
                      </Badge>
                      <Badge
                        variant={
                          YOUDEN_ERROR_META[youdenQuery.data.summary.dominant_error]
                            .variant
                        }
                      >
                        {
                          YOUDEN_ERROR_META[youdenQuery.data.summary.dominant_error]
                            .label
                        }
                      </Badge>
                    </div>
                    <p className="text-xs text-muted-foreground">
                      {
                        YOUDEN_ERROR_META[youdenQuery.data.summary.dominant_error]
                          .description
                      }
                    </p>

                    <div className="rounded-md border border-border bg-card p-3">
                      <React.Suspense fallback={<ChartSuspenseFallback />}>
                        <YoudenChartCanvas data={youdenQuery.data} />
                      </React.Suspense>
                    </div>

                    {youdenQuery.data.points.length > 0 ? (
                      <div
                        tabIndex={0}
                        role="region"
                        aria-label="Bảng dữ liệu cặp điểm Youden Plot"
                        className="clinical-table-wrap max-h-[240px]"
                      >
                        <table className="clinical-table">
                          <caption className="sr-only">
                            Chi tiết các cặp Z-score và khoảng cách chéo trên biểu đồ Youden Plot
                          </caption>
                          <thead>
                            <tr>
                              <th scope="col">Thời điểm</th>
                              <th scope="col">Ghép cặp</th>
                              <th scope="col" className="num-col">
                                Z(X) Mức {youdenQuery.data.chain_x.level_no}
                              </th>
                              <th scope="col" className="num-col">
                                Z(Y) Mức {youdenQuery.data.chain_y.level_no}
                              </th>
                              <th scope="col" className="num-col">
                                Khoảng cách chéo (SD)
                              </th>
                              <th scope="col">Phân vùng</th>
                            </tr>
                          </thead>
                          <tbody>
                            {youdenQuery.data.points.map((pt) => (
                              <tr key={`${pt.run_x_id}-${pt.run_y_id}`}>
                                <th scope="row" className="whitespace-nowrap tabular-nums">
                                  {formatDateTimeVn(pt.measured_at)}
                                </th>
                                <td>
                                  <Badge variant="outline">
                                    {pt.pair_mode === "BATCH" ? "Cùng lượt" : "Cùng ngày"}
                                  </Badge>
                                </td>
                                <td className="num-col">
                                  {formatSignedFiniteNumber(pt.z_x, 2)}
                                </td>
                                <td className="num-col">
                                  {formatSignedFiniteNumber(pt.z_y, 2)}
                                </td>
                                <td className="num-col">
                                  {formatSignedFiniteNumber(pt.diagonal_distance, 2)}
                                </td>
                                <td>
                                  {pt.within_2sd ? (
                                    <Badge variant="success">Trong ±2SD</Badge>
                                  ) : pt.within_3sd ? (
                                    <Badge variant="warning">±2SD đến ±3SD</Badge>
                                  ) : (
                                    <Badge variant="destructive">Vượt ±3SD</Badge>
                                  )}
                                </td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    ) : null}
                  </>
                ) : null}
              </div>
            ) : null}

            {/* Panel C: OPSpecs */}
            {chartKind === "opspecs" ? (
              <div
                id={`${baseId}-chart-panel-opspecs`}
                role="tabpanel"
                aria-labelledby={`${baseId}-chart-tab-opspecs`}
                className="space-y-3"
              >
                <div className="max-w-md space-y-1">
                  <Label htmlFor={`${baseId}-opspecs-chain`} className="text-xs">
                    Chuỗi IQC phân tích OPSpecs
                  </Label>
                  <Select
                    id={`${baseId}-opspecs-chain`}
                    value={selectedChainId}
                    onChange={(e) => setSelectedChainId(e.target.value)}
                  >
                    {quantChains.length === 0 ? (
                      <option value="">Chưa có chuỗi định lượng</option>
                    ) : null}
                    {quantChains.map((c) => (
                      <option key={c.chain_id} value={c.chain_id}>
                        {c.equipment_name} · {c.test_code} Mức {c.level_no} (
                        {c.lot_number}, TEa:{" "}
                        {formatFiniteNumber(c.tea_percent, 1, "%")})
                      </option>
                    ))}
                  </Select>
                </div>

                {opSpecsQuery.isError ? (
                  <Alert variant="destructive">
                    <AlertCircle className="size-4" aria-hidden="true" />
                    <AlertDescription>
                      {extractApiErrorMessage(
                        opSpecsQuery.error,
                        "Không thể tải dữ liệu biểu đồ OPSpecs.",
                      )}
                    </AlertDescription>
                  </Alert>
                ) : opSpecsQuery.isLoading ? (
                  <ChartSuspenseFallback />
                ) : opSpecsQuery.data ? (
                  <>
                    <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-5">
                      <div className="rounded-md border border-border bg-card px-3 py-2">
                        <div className="text-[11px] text-muted-foreground">TEa%</div>
                        <div className="text-sm font-bold tabular-nums">
                          {formatFiniteNumber(opSpecsQuery.data.tea_percent, 2, "%")}
                        </div>
                      </div>
                      <div className="rounded-md border border-border bg-card px-3 py-2">
                        <div className="text-[11px] text-muted-foreground">CV%</div>
                        <div className="text-sm font-bold tabular-nums">
                          {formatFiniteNumber(opSpecsQuery.data.cv_percent, 2, "%")}
                        </div>
                      </div>
                      <div className="rounded-md border border-border bg-card px-3 py-2">
                        <div className="text-[11px] text-muted-foreground">|Bias%|</div>
                        <div className="text-sm font-bold tabular-nums">
                          {formatFiniteNumber(
                            opSpecsQuery.data.bias_percent !== null
                              ? Math.abs(opSpecsQuery.data.bias_percent)
                              : null,
                            2,
                            "%",
                          )}
                        </div>
                      </div>
                      <div className="rounded-md border border-border bg-card px-3 py-2">
                        <div className="text-[11px] text-muted-foreground">Sigma</div>
                        <div className="text-sm font-bold tabular-nums">
                          {formatFiniteNumber(opSpecsQuery.data.sigma, 2)}
                        </div>
                      </div>
                      <div className="col-span-2 rounded-md border border-border bg-card px-3 py-2 sm:col-span-1">
                        <div className="text-[11px] text-muted-foreground">
                          Đạt 6σ?
                        </div>
                        <div className="mt-0.5">
                          {opSpecsQuery.data.operating_point ? (
                            opSpecsQuery.data.operating_point.within_6_sigma ? (
                              <Badge variant="success">Đạt 6σ</Badge>
                            ) : (
                              <Badge variant="warning">Chưa đạt 6σ</Badge>
                            )
                          ) : (
                            <Badge variant="secondary">Chưa xác định</Badge>
                          )}
                        </div>
                      </div>
                    </div>

                    {opSpecsQuery.data.sigma_reason ? (
                      <Alert variant="warning">
                        <AlertTriangle className="size-4" aria-hidden="true" />
                        <AlertDescription>
                          {opSpecsQuery.data.sigma_reason_message ??
                            SIGMA_REASON_FALLBACK_LABELS[
                              opSpecsQuery.data.sigma_reason
                            ] ??
                            "Chưa đủ điều kiện tính điểm vận hành OPSpecs."}
                        </AlertDescription>
                      </Alert>
                    ) : null}

                    {opSpecsQuery.data.tea_percent &&
                    opSpecsQuery.data.sigma_lines.length > 0 ? (
                      <>
                        <div className="rounded-md border border-border bg-card p-3">
                          <React.Suspense fallback={<ChartSuspenseFallback />}>
                            <OpSpecsChartCanvas data={opSpecsQuery.data} />
                          </React.Suspense>
                        </div>

                        <div
                          tabIndex={0}
                          role="region"
                          aria-label="Bảng các đường ranh giới OPSpecs theo mức Sigma"
                          className="clinical-table-wrap"
                        >
                          <table className="clinical-table">
                            <caption className="sr-only">
                              Các đường ranh giới OPSpecs và quy tắc Westgard khuyến nghị
                            </caption>
                            <thead>
                              <tr>
                                <th scope="col">Mức Sigma</th>
                                <th scope="col" className="num-col">
                                  CV% tối đa (khi Bias = 0)
                                </th>
                                <th scope="col" className="num-col">
                                  |Bias%| tối đa (khi CV = 0)
                                </th>
                                <th scope="col">Vùng luật Westgard khuyến nghị</th>
                              </tr>
                            </thead>
                            <tbody>
                              {opSpecsQuery.data.sigma_lines.map((line) => (
                                <tr key={line.sigma_level}>
                                  <th scope="row" className="font-medium">
                                    {line.label}
                                  </th>
                                  <td className="num-col">
                                    {formatFiniteNumber(line.cv_intercept, 2, "%")}
                                  </td>
                                  <td className="num-col">
                                    {formatFiniteNumber(line.bias_intercept, 2, "%")}
                                  </td>
                                  <td className="text-xs text-muted-foreground">
                                    {line.sigma_level === 6
                                      ? "1-3s (2 mức/lượt, tối đa 1.000 mẫu BN)"
                                      : line.sigma_level === 5
                                        ? "1-3s / 2-2s / R-4s (2 mức/lượt, tối đa 450 mẫu)"
                                        : line.sigma_level === 4
                                          ? "1-3s / 2-2s / R-4s / 4-1s (2–4 mức/lượt)"
                                          : "Đa quy tắc đầy đủ kèm 10x (4–6 mức/lượt)"}
                                  </td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      </>
                    ) : null}
                  </>
                ) : (
                  <div className="rounded-md border border-dashed border-border bg-card p-6 text-center text-xs text-muted-foreground">
                    Chọn một chuỗi IQC định lượng để xem biểu đồ OPSpecs.
                  </div>
                )}
              </div>
            ) : null}
          </div>
        </CardContent>
      </Card>

      {/* ================================================================= */}
      {/* KHU VỰC 2: CHỐT SỔ THÁNG BẤT BIẾN (3 BƯỚC + LỊCH SỬ SHA-256)      */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex items-center gap-2 text-base">
                <Lock className="size-4 text-super" aria-hidden="true" />
                Chốt sổ tháng nội kiểm bất biến (SHA-256)
              </CardTitle>
              <CardDescription>
                {simplified
                  ? "Xem tình trạng chốt sổ tháng và mã xác thực SHA-256 theo từng khoa/bộ phận."
                  : "Quy trình 3 bước: Xem trước kỳ tháng → QA rà soát → Ký chốt sổ khóa bất biến toàn bộ lượt chạy & phiếu định tính trong tháng."}
              </CardDescription>
            </div>
            {preview ? (
              <Badge variant={MONTH_LOCK_STATUS_META[lockStatus].variant}>
                {MONTH_LOCK_STATUS_META[lockStatus].label}
              </Badge>
            ) : null}
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          {/* Chọn kỳ tháng & khoa chốt sổ */}
          <div className="flex flex-wrap items-end justify-between gap-3">
            <div className="grid w-full grid-cols-1 gap-3 sm:w-auto sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-lock-ym`} className="text-xs">
                  Kỳ tháng chốt sổ
                </Label>
                <Input
                  id={`${baseId}-lock-ym`}
                  type="month"
                  value={lockPeriodYm}
                  onChange={(e) => setLockPeriodYm(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-lock-dept`} className="text-xs">
                  Khoa / Bộ phận
                </Label>
                <Select
                  id={`${baseId}-lock-dept`}
                  value={lockDepartment}
                  onChange={(e) => setLockDepartment(e.target.value)}
                >
                  {departmentOptions.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>
            </div>

            {/* Cụm nút hành động quản trị (ẩn hoàn toàn với VIEWER và LAB_STAFF) */}
            {canManageIqc && !isViewer ? (
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={
                    !preview ||
                    monthPreviewQuery.isFetching ||
                    monthPreviewQuery.isError ||
                    !/^\d{4}-\d{2}$/.test(lockPeriodYm) ||
                    lockStatus === "LOCKED" ||
                    qaCheckMutation.isPending
                  }
                  onClick={() => {
                    qaCheckMutation.reset();
                    setQaNote("");
                    setQaDialogOpen(true);
                  }}
                >
                  <ClipboardCheck className="size-4" aria-hidden="true" />
                  <span>QA rà soát</span>
                </Button>

                <Button
                  type="button"
                  variant="super"
                  size="sm"
                  disabled={
                    !preview ||
                    monthPreviewQuery.isFetching ||
                    monthPreviewQuery.isError ||
                    !/^\d{4}-\d{2}$/.test(lockPeriodYm) ||
                    lockStatus === "LOCKED" ||
                    pendingStaging > 0 ||
                    lockMonthMutation.isPending
                  }
                  onClick={() => {
                    lockMonthMutation.reset();
                    setLockNote("");
                    setLockDialogOpen(true);
                  }}
                >
                  <Lock className="size-4" aria-hidden="true" />
                  <span>Chốt sổ tháng</span>
                </Button>

                {preview && lockStatus === "LOCKED" && canReopenLockedPeriod ? (
                  <Button
                    type="button"
                    variant="destructive"
                    size="sm"
                    disabled={reopenMonthMutation.isPending}
                    onClick={() =>
                      openReopenModal(lockDepartment, lockPeriodYm)
                    }
                  >
                    <LockOpen className="size-4" aria-hidden="true" />
                    <span>Mở lại kỳ</span>
                  </Button>
                ) : null}
              </div>
            ) : null}
          </div>

          {monthPreviewQuery.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  monthPreviewQuery.error,
                  "Không thể xem trước dữ liệu chốt sổ tháng.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Cảnh báo nổi bật điểm chờ duyệt Staging / REJECT chưa xử lý / Định tính nháp */}
          {pendingStaging > 0 ? (
            <Alert variant="destructive">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertTitle>
                Còn {pendingStaging} điểm IQC từ máy tự động chưa được duyệt
              </AlertTitle>
              <AlertDescription>
                Hệ thống chặn thao tác Chốt sổ tháng cho tới khi toàn bộ điểm IQC tự động
                từ máy XN / LIS trong kỳ được rà soát và phê duyệt hoàn tất ở Tab 1.
              </AlertDescription>
            </Alert>
          ) : null}

          {unresolvedReject > 0 || draftQual > 0 ? (
            <Alert variant="warning">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertTitle>Lưu ý rà soát chất lượng trước khi chốt sổ</AlertTitle>
              <AlertDescription className="space-y-0.5">
                {unresolvedReject > 0 ? (
                  <p>
                    • Còn <strong className="tabular-nums">{unresolvedReject}</strong> điểm
                    vi phạm REJECT chưa có ghi chú khắc phục hoặc liên kết phiếu SKPH (/capa).
                  </p>
                ) : null}
                {draftQual > 0 ? (
                  <p>
                    • Còn <strong className="tabular-nums">{draftQual}</strong> phiếu IQC
                    Định tính ở trạng thái Nháp chưa được ký duyệt.
                  </p>
                ) : null}
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Thẻ tóm tắt xem trước kỳ tháng */}
          {preview ? (
            <>
              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4 lg:grid-cols-7">
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">Chuỗi IQC</div>
                  <div className="text-base font-bold tabular-nums">
                    {preview.summary.total_chains}
                  </div>
                </div>
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">Lượt chạy</div>
                  <div className="text-base font-bold tabular-nums">
                    {preview.summary.total_runs}
                  </div>
                </div>
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">Loại trừ</div>
                  <div className="text-base font-bold tabular-nums text-muted-foreground">
                    {preview.summary.total_excluded}
                  </div>
                </div>
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">
                    Cảnh báo / Từ chối
                  </div>
                  <div className="text-base font-bold tabular-nums">
                    <span className="text-amber-700">{preview.summary.total_warning}</span>
                    {" / "}
                    <span className="text-destructive">
                      {preview.summary.total_reject}
                    </span>
                  </div>
                </div>
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">
                    Từ chối chưa xử lý
                  </div>
                  <div
                    className={cn(
                      "text-base font-bold tabular-nums",
                      unresolvedReject > 0 ? "text-amber-700" : "text-success",
                    )}
                  >
                    {unresolvedReject}
                  </div>
                </div>
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">
                    Chờ duyệt tự động
                  </div>
                  <div
                    className={cn(
                      "text-base font-bold tabular-nums",
                      pendingStaging > 0 ? "text-destructive" : "text-success",
                    )}
                  >
                    {pendingStaging}
                  </div>
                </div>
                <div className="rounded-md border border-border bg-background px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">
                    Định tính (Nháp/Tổng)
                  </div>
                  <div className="text-base font-bold tabular-nums">
                    {preview.summary.draft_qualitative_count} /{" "}
                    {preview.summary.total_qualitative_records}
                  </div>
                </div>
              </div>

              {/* Thông tin dấu vết kiểm duyệt hiện tại của kỳ */}
              {preview.lock_record ? (
                <div className="flex flex-wrap items-center gap-x-5 gap-y-2 rounded-md border border-border bg-background px-3.5 py-2.5 text-xs">
                  {preview.lock_record.qa_checked_at ? (
                    <span>
                      <strong className="text-foreground">QA rà soát:</strong>{" "}
                      {preview.lock_record.qa_checked_by_name ?? "—"} (
                      {formatDateTimeVn(preview.lock_record.qa_checked_at)})
                    </span>
                  ) : null}
                  {preview.lock_record.locked_at ? (
                    <span>
                      <strong className="text-foreground">Chốt sổ:</strong>{" "}
                      {preview.lock_record.locked_by_name ?? "—"} (
                      {formatDateTimeVn(preview.lock_record.locked_at)})
                    </span>
                  ) : null}
                  {preview.lock_record.integrity_hash ? (
                    <span className="inline-flex items-center gap-1.5">
                      <strong className="text-foreground">SHA-256:</strong>
                      <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px]">
                        {shortHash(preview.lock_record.integrity_hash)}
                      </code>
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="h-6 px-1.5 text-[11px]"
                        onClick={() =>
                          void handleCopyHash(
                            "preview",
                            preview.lock_record?.integrity_hash ?? "",
                          )
                        }
                        aria-label="Sao chép mã băm SHA-256 kỳ chốt sổ"
                      >
                        {copiedHashKey === "preview" ? (
                          <>
                            <Check className="size-3 text-success" aria-hidden="true" />
                            <span>Đã chép</span>
                          </>
                        ) : (
                          <>
                            <Copy className="size-3" aria-hidden="true" />
                            <span>Sao chép</span>
                          </>
                        )}
                      </Button>
                    </span>
                  ) : null}
                  {preview.lock_record.status === "REOPENED" &&
                  preview.lock_record.reopen_reason ? (
                    <span className="text-amber-800">
                      <strong>Đã mở lại bởi</strong>{" "}
                      {preview.lock_record.reopened_by_name ?? "—"}:{" "}
                      {preview.lock_record.reopen_reason}
                    </span>
                  ) : null}
                </div>
              ) : null}

              {/* Bảng trạng thái snapshot các chuỗi trong kỳ xem trước */}
              {preview.chains.length > 0 ? (
                <div
                  tabIndex={0}
                  role="region"
                  aria-label="Danh sách chuỗi nội kiểm trong kỳ chốt sổ"
                  className="clinical-table-wrap max-h-[260px]"
                >
                  <table className="clinical-table">
                    <caption className="sr-only">
                      Trạng thái rà soát và chỉ số chốt sổ của từng chuỗi trong kỳ tháng
                    </caption>
                    <thead>
                      <tr>
                        <th scope="col">Chuỗi IQC</th>
                        <th scope="col" className="num-col">
                          n
                        </th>
                        <th scope="col" className="num-col">
                          Cảnh báo / Từ chối
                        </th>
                        <th scope="col" className="num-col">
                          Sigma
                        </th>
                        <th scope="col">Trạng thái bản ghi</th>
                      </tr>
                    </thead>
                    <tbody>
                      {preview.chains.map((c) => (
                        <tr key={c.chain_id}>
                          <th scope="row">
                            <span className="font-medium">{c.test_code}</span> · Mức{" "}
                            {c.level_no} ({c.lot_number})
                            <span className="ml-1.5 text-xs text-muted-foreground">
                              — {c.equipment_name}
                            </span>
                          </th>
                          <td className="num-col">{c.n}</td>
                          <td className="num-col">
                            {c.n_warning} / {c.n_reject}
                          </td>
                          <td className="num-col">
                            {formatFiniteNumber(c.sigma, 2)}
                          </td>
                          <td>
                            <Badge
                              variant={
                                SNAPSHOT_STATUS_META[c.snapshot_status].variant
                              }
                            >
                              {SNAPSHOT_STATUS_META[c.snapshot_status].label}
                            </Badge>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : null}
            </>
          ) : monthPreviewQuery.isLoading ? (
            <div className="flex items-center justify-center gap-2 py-6 text-xs text-muted-foreground">
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              <span>Đang tổng hợp dữ liệu kỳ chốt sổ…</span>
            </div>
          ) : null}

          {/* Bảng lịch sử các kỳ chốt sổ tháng */}
          <div className="space-y-2 border-t border-border pt-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3
                id={`${baseId}-locks-history-heading`}
                className="flex items-center gap-1.5 text-sm font-semibold text-foreground"
              >
                <ShieldCheck className="size-4 text-super" aria-hidden="true" />
                Lịch sử hồ sơ chốt sổ tháng
              </h3>

              <div className="flex flex-wrap items-center gap-2">
                <div className="flex items-center gap-1.5">
                  <Label htmlFor={`${baseId}-hist-year`} className="text-xs">
                    Năm
                  </Label>
                  <Input
                    id={`${baseId}-hist-year`}
                    type="number"
                    min="2000"
                    max="2100"
                    value={locksFilterYear}
                    onChange={(e) => setLocksFilterYear(e.target.value)}
                    className="h-8 w-24 text-xs"
                  />
                </div>
                <div className="flex items-center gap-1.5">
                  <Label htmlFor={`${baseId}-hist-status`} className="text-xs">
                    Trạng thái
                  </Label>
                  <Select
                    id={`${baseId}-hist-status`}
                    value={locksFilterStatus}
                    onChange={(e) =>
                      setLocksFilterStatus(
                        e.target.value as MonthLockStatus | "",
                      )
                    }
                    className="h-8 w-36 text-xs"
                  >
                    <option value="">Tất cả</option>
                    <option value="OPEN">Đang mở</option>
                    <option value="LOCKED">Đã chốt sổ</option>
                    <option value="REOPENED">Đã mở lại</option>
                  </Select>
                </div>
              </div>
            </div>

            <div
              tabIndex={0}
              role="region"
              aria-labelledby={`${baseId}-locks-history-heading`}
              className="clinical-table-wrap max-h-[320px]"
            >
              <table className="clinical-table">
                <caption className="sr-only">
                  Lịch sử chốt sổ tháng kèm người ký duyệt, thời điểm và mã băm SHA-256
                </caption>
                <thead>
                  <tr>
                    <th scope="col">Kỳ tháng</th>
                    <th scope="col">Khoa / Bộ phận</th>
                    <th scope="col">Trạng thái</th>
                    <th scope="col">QA rà soát</th>
                    <th scope="col">Người chốt &amp; Thời điểm</th>
                    <th scope="col">Mã băm SHA-256</th>
                    {canReopenLockedPeriod && !isViewer ? (
                      <th scope="col">Thao tác</th>
                    ) : null}
                  </tr>
                </thead>
                <tbody>
                  {monthLocksQuery.isError ? (
                    <tr>
                      <td
                        colSpan={canReopenLockedPeriod && !isViewer ? 7 : 6}
                        className="p-3"
                      >
                        <Alert variant="destructive">
                          <AlertCircle className="size-4" aria-hidden="true" />
                          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                            <span>
                              {extractApiErrorMessage(
                                monthLocksQuery.error,
                                "Không thể tải lịch sử hồ sơ chốt sổ tháng.",
                              )}
                            </span>
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              onClick={() => void monthLocksQuery.refetch()}
                            >
                              Thử lại
                            </Button>
                          </AlertDescription>
                        </Alert>
                      </td>
                    </tr>
                  ) : monthLocksQuery.isLoading ? (
                    <tr>
                      <td
                        colSpan={canReopenLockedPeriod && !isViewer ? 7 : 6}
                        className="py-6 text-center text-muted-foreground"
                      >
                        Đang tải lịch sử chốt sổ…
                      </td>
                    </tr>
                  ) : (monthLocksQuery.data?.items.length ?? 0) === 0 ? (
                    <tr>
                      <td
                        colSpan={canReopenLockedPeriod && !isViewer ? 7 : 6}
                        className="py-6 text-center text-muted-foreground"
                      >
                        {filterYearValid
                          ? `Chưa có hồ sơ chốt sổ nào trong năm ${parsedFilterYear}.`
                          : "Chưa có hồ sơ chốt sổ nào khớp bộ lọc hiện tại."}
                      </td>
                    </tr>
                  ) : (
                    monthLocksQuery.data!.items.map((rec) => {
                      const stMeta = MONTH_LOCK_STATUS_META[rec.status];
                      const copyId = `lock-${rec.id}`;
                      return (
                        <tr key={rec.id}>
                          <th scope="row" className="font-semibold tabular-nums">
                            {rec.period_ym}
                          </th>
                          <td>{formatDepartmentLabel(rec.department)}</td>
                          <td>
                            <Badge variant={stMeta.variant}>{stMeta.label}</Badge>
                          </td>
                          <td className="text-xs">
                            {rec.qa_checked_at ? (
                              <>
                                <div>{rec.qa_checked_by_name ?? "—"}</div>
                                <div className="text-[11px] text-muted-foreground tabular-nums">
                                  {formatDateTimeVn(rec.qa_checked_at)}
                                </div>
                              </>
                            ) : (
                              "—"
                            )}
                          </td>
                          <td className="text-xs">
                            {rec.locked_at ? (
                              <>
                                <div>{rec.locked_by_name ?? "—"}</div>
                                <div className="text-[11px] text-muted-foreground tabular-nums">
                                  {formatDateTimeVn(rec.locked_at)}
                                </div>
                              </>
                            ) : (
                              "—"
                            )}
                          </td>
                          <td>
                            {rec.integrity_hash ? (
                              <div className="inline-flex items-center gap-1">
                                <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px]">
                                  {shortHash(rec.integrity_hash)}
                                </code>
                                <Button
                                  type="button"
                                  variant="ghost"
                                  size="icon"
                                  className="size-7"
                                  onClick={() =>
                                    void handleCopyHash(
                                      copyId,
                                      rec.integrity_hash ?? "",
                                    )
                                  }
                                  aria-label={`Sao chép mã băm SHA-256 kỳ ${rec.period_ym} ${formatDepartmentLabel(rec.department)}`}
                                >
                                  {copiedHashKey === copyId ? (
                                    <Check
                                      className="size-3.5 text-success"
                                      aria-hidden="true"
                                    />
                                  ) : (
                                    <Copy className="size-3.5" aria-hidden="true" />
                                  )}
                                </Button>
                              </div>
                            ) : (
                              "—"
                            )}
                          </td>
                          {canReopenLockedPeriod && !isViewer ? (
                            <td>
                              {rec.status === "LOCKED" ? (
                                <Button
                                  type="button"
                                  variant="outline"
                                  size="sm"
                                  className="h-7 px-2 text-xs text-destructive hover:text-destructive"
                                  onClick={() =>
                                    openReopenModal(rec.department, rec.period_ym)
                                  }
                                >
                                  <LockOpen className="size-3.5" aria-hidden="true" />
                                  <span>Mở lại</span>
                                </Button>
                              ) : (
                                <span className="text-xs text-muted-foreground">—</span>
                              )}
                            </td>
                          ) : null}
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* ================================================================= */}
      {/* CÁC HỘP THOẠI NATIVE <dialog> CHO QUY TRÌNH CHỐT SỔ               */}
      {/* ================================================================= */}
      {canManageIqc && !isViewer ? (
        <>
      <ModalDialog
        open={qaDialogOpen}
        onClose={closeQaDialog}
        title={`QA rà soát kỳ ${lockPeriodYm}`}
        description={`Khoa ${formatDepartmentLabel(lockDepartment)} — ghi nhận bước rà soát QA trước khi ký chốt sổ tháng.`}
        preventClose={qaCheckMutation.isPending}
      >
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (qaCheckMutation.isPending) return;
            qaCheckMutation.mutate();
          }}
        >
          {qaCheckMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  qaCheckMutation.error,
                  "Không thể ghi nhận QA rà soát kỳ tháng.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}
          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-qa-note`} className="text-xs">
              Ghi chú rà soát QA (tùy chọn, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-qa-note`}
              rows={3}
              maxLength={1000}
              value={qaNote}
              onChange={(e) => setQaNote(e.target.value)}
              placeholder="Ví dụ: Đã đối chiếu toàn bộ điểm vi phạm 1-2s/1-3s và phiếu SKPH trong tháng."
            />
          </div>
          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-dialog-autofocus=""
              disabled={qaCheckMutation.isPending}
              onClick={closeQaDialog}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              size="sm"
              disabled={qaCheckMutation.isPending}
            >
              {qaCheckMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : (
                <ClipboardCheck className="size-3.5" aria-hidden="true" />
              )}
              <span>Xác nhận QA rà soát</span>
            </Button>
          </div>
        </form>
      </ModalDialog>

      <ConfirmDialog
        open={lockDialogOpen}
        onClose={closeLockDialog}
        onConfirm={() => {
          if (lockMonthMutation.isPending) return;
          lockMonthMutation.mutate();
        }}
        title={`Xác nhận chốt sổ tháng ${lockPeriodYm}`}
        description={`Khoa ${formatDepartmentLabel(lockDepartment)} — thao tác nguyên tử tạo mã băm SHA-256 và khóa chỉnh sửa toàn bộ điểm IQC & phiếu định tính trong tháng.`}
        confirmLabel="Ký chốt sổ tháng"
        cancelLabel="Hủy bỏ"
        focusCancel
        busy={lockMonthMutation.isPending}
      >
        <div className="space-y-3">
          {lockMonthMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  lockMonthMutation.error,
                  "Không thể chốt sổ tháng nội kiểm.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}
          <div className="rounded-md border border-super/30 bg-super/5 p-3 text-xs text-foreground">
            <p>
              <strong>Tổng hợp kỳ:</strong>{" "}
              <span className="tabular-nums">
                {preview?.summary.total_chains ?? 0} chuỗi ·{" "}
                {preview?.summary.total_runs ?? 0} lượt chạy ·{" "}
                {preview?.summary.total_reject ?? 0} điểm Từ chối ·{" "}
                {preview?.summary.total_qualitative_records ?? 0} phiếu định tính
              </span>
              .
            </p>
            <p className="mt-1 text-muted-foreground">
              Sau khi chốt sổ, chỉ tài khoản có cờ <code>REOPEN_LOCKED_PERIOD</code> mới
              có thể mở lại kỳ kèm lý do kiểm toán bắt buộc.
            </p>
          </div>
          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-lock-note`} className="text-xs">
              Ghi chú chốt sổ (tùy chọn, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-lock-note`}
              rows={2}
              maxLength={1000}
              value={lockNote}
              onChange={(e) => setLockNote(e.target.value)}
              placeholder="Ví dụ: Đủ dữ liệu nội kiểm định lượng và định tính trong tháng."
            />
          </div>
        </div>
      </ConfirmDialog>
        </>
      ) : null}

      {canReopenLockedPeriod && !isViewer ? (
      <ConfirmDialog
        open={reopenDialogOpen}
        onClose={closeReopenDialog}
        onConfirm={() => {
          if (reopenMonthMutation.isPending) return;
          setReopenReasonTouched(true);
          if (reopenReason.trim().length < 5) return;
          reopenMonthMutation.mutate();
        }}
        title={`Mở lại kỳ đã chốt sổ ${reopenTarget?.period_ym ?? lockPeriodYm}`}
        description={`Khoa ${formatDepartmentLabel(reopenTarget?.department ?? lockDepartment)} — yêu cầu quyền REOPEN_LOCKED_PERIOD và ghi nhật ký kiểm toán rủi ro cao.`}
        confirmLabel="Xác nhận mở lại kỳ"
        cancelLabel="Hủy bỏ"
        destructive
        focusCancel
        busy={reopenMonthMutation.isPending}
      >
        <div className="space-y-2.5">
          {reopenMonthMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  reopenMonthMutation.error,
                  "Không thể mở lại kỳ đã chốt sổ.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}
          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-reopen-reason`} className="text-xs">
              Lý do mở lại kỳ <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <Textarea
              id={`${baseId}-reopen-reason`}
              rows={3}
              required
              minLength={5}
              maxLength={1000}
              value={reopenReason}
              aria-invalid={reopenReasonError ? "true" : "false"}
              aria-describedby={reopenReasonError ? `${baseId}-reopen-err` : undefined}
              onBlur={() => setReopenReasonTouched(true)}
              onChange={(e) => setReopenReason(e.target.value)}
              placeholder="Nhập lý do chuyên môn tối thiểu 5 ký tự (không nhập thông tin bệnh nhân)…"
            />
            {reopenReasonError ? (
              <p
                id={`${baseId}-reopen-err`}
                className="text-xs font-medium text-destructive"
                role="alert"
              >
                {reopenReasonError}
              </p>
            ) : null}
          </div>
        </div>
      </ConfirmDialog>
      ) : null}
    </div>
  );
}
