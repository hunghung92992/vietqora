import * as React from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  CheckCircle2,
  Loader2,
  Play,
  PlusCircle,
  ShieldAlert,
} from "lucide-react";

import { findActiveControlLimit, roundHalfUp, todayIsoDate } from "@/components/iqc/iqc-helpers";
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
import {
  ApiError,
  apiClient,
  type EvaluateChainResponse,
  type IqcChainDto,
  type IqcControlLimitDto,
  type IqcLotDto,
} from "@/lib/api";
import { cn } from "@/lib/utils";

export interface MeasurementEntryCardProps {
  chain: IqcChainDto | null;
  unit: string;
  levelsCount: number;
  lots: IqcLotDto[];
  controlLimits: IqcControlLimitDto[];
  defaultLotId: string;
  defaultLevelNo?: number;
  onOpenCreateLimit: () => void;
}

const SELECT_CLASS =
  "flex h-9 w-full rounded-md border border-input bg-card px-3 py-1 text-sm shadow-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

export function MeasurementEntryCard({
  chain,
  unit,
  levelsCount,
  lots,
  controlLimits,
  defaultLotId,
  defaultLevelNo,
  onOpenCreateLimit,
}: MeasurementEntryCardProps) {
  const queryClient = useQueryClient();
  const headingId = React.useId();
  const valueErrorId = React.useId();

  const [runDate, setRunDate] = React.useState(todayIsoDate());
  const [runIndex, setRunIndex] = React.useState("1");
  const [lotId, setLotId] = React.useState(defaultLotId);
  const [levelNo, setLevelNo] = React.useState(defaultLevelNo ?? 1);
  const [measuredText, setMeasuredText] = React.useState("");
  const [isExcluded, setIsExcluded] = React.useState(false);
  const [exclusionReason, setExclusionReason] = React.useState("");
  const [fieldError, setFieldError] = React.useState<string | null>(null);
  const [lastEvaluation, setLastEvaluation] = React.useState<EvaluateChainResponse | null>(null);

  React.useEffect(() => {
    if (defaultLotId) {
      setLotId(defaultLotId);
    } else if (lots[0] && !lots.some((l) => l.id === lotId)) {
      setLotId(lots[0].id);
    }
  }, [defaultLotId, lots, lotId]);

  React.useEffect(() => {
    if (defaultLevelNo && defaultLevelNo >= 1 && defaultLevelNo <= Math.max(1, levelsCount)) {
      setLevelNo(defaultLevelNo);
    } else if (levelNo > Math.max(1, levelsCount)) {
      setLevelNo(1);
    }
  }, [defaultLevelNo, levelsCount, levelNo]);

  const activeLimit = React.useMemo(
    () => findActiveControlLimit(controlLimits, lotId || undefined, levelNo),
    [controlLimits, lotId, levelNo],
  );

  const parsedValue = React.useMemo(() => {
    const trimmed = measuredText.trim().replace(",", ".");
    if (!trimmed) return null;
    const n = Number(trimmed);
    return Number.isFinite(n) ? n : null;
  }, [measuredText]);

  const previewSdi = React.useMemo(() => {
    if (parsedValue === null || !activeLimit || activeLimit.sd <= 0) return null;
    return (parsedValue - activeLimit.mean) / activeLimit.sd;
  }, [parsedValue, activeLimit]);

  const invalidateIqcQueries = React.useCallback(() => {
    queryClient.invalidateQueries({ queryKey: ["iqc-measurements"] });
    queryClient.invalidateQueries({ queryKey: ["iqc-violations"] });
  }, [queryClient]);

  const submitMutation = useMutation({
    mutationFn: async (payload: {
      chainId: string;
      run_date: string;
      run_index: number;
      lot_id: string;
      level_no: number;
      measured_value: number;
      is_excluded_from_stats: boolean;
      exclusion_reason?: string;
    }) => {
      await apiClient.createMeasurement(payload.chainId, {
        run_date: payload.run_date,
        run_index: payload.run_index,
        lot_id: payload.lot_id,
        level_no: payload.level_no,
        measured_value: payload.measured_value,
        is_excluded_from_stats: payload.is_excluded_from_stats,
        exclusion_reason: payload.exclusion_reason,
      });

      return apiClient.evaluateIqcChain(payload.chainId, {
        run_date: payload.run_date,
        run_index: payload.run_index,
      });
    },
    onSuccess: (evaluation) => {
      setLastEvaluation(evaluation);
      setMeasuredText("");
      setIsExcluded(false);
      setExclusionReason("");
      setFieldError(null);
      invalidateIqcQueries();
    },
  });

  const reEvaluateMutation = useMutation({
    mutationFn: (payload: { chainId: string; run_date: string; run_index: number }) =>
      apiClient.evaluateIqcChain(payload.chainId, {
        run_date: payload.run_date,
        run_index: payload.run_index,
      }),
    onSuccess: (evaluation) => {
      setLastEvaluation(evaluation);
      invalidateIqcQueries();
    },
  });

  const handleSubmit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setFieldError(null);

    if (!chain) {
      setFieldError("Vui lòng chọn chuỗi QC trước khi nhập điểm đo.");
      return;
    }
    if (!lotId) {
      setFieldError("Vui lòng chọn lô QC.");
      return;
    }
    const idx = Number.parseInt(runIndex, 10);
    if (!Number.isFinite(idx) || idx < 1) {
      setFieldError("Lượt chạy phải là số nguyên dương (>= 1).");
      return;
    }
    if (parsedValue === null) {
      setFieldError("Vui lòng nhập giá trị đo hợp lệ (chấp nhận dấu chấm hoặc phẩy).");
      return;
    }
    if (isExcluded && !exclusionReason.trim()) {
      setFieldError("Bắt buộc nhập lý do khi loại điểm đo khỏi thống kê.");
      return;
    }

    submitMutation.mutate({
      chainId: chain.id,
      run_date: runDate,
      run_index: idx,
      lot_id: lotId,
      level_no: levelNo,
      measured_value: parsedValue,
      is_excluded_from_stats: isExcluded,
      exclusion_reason: isExcluded ? exclusionReason.trim() : undefined,
    });
  };

  const handleEvaluateOnly = () => {
    setFieldError(null);
    if (!chain) {
      setFieldError("Vui lòng chọn chuỗi QC để đánh giá.");
      return;
    }
    const idx = Number.parseInt(runIndex, 10);
    if (!Number.isFinite(idx) || idx < 1) {
      setFieldError("Lượt chạy phải >= 1.");
      return;
    }
    reEvaluateMutation.mutate({
      chainId: chain.id,
      run_date: runDate,
      run_index: idx,
    });
  };

  const apiError =
    submitMutation.error instanceof ApiError
      ? submitMutation.error
      : reEvaluateMutation.error instanceof ApiError
        ? reEvaluateMutation.error
        : null;

  const isBusy = submitMutation.isPending || reEvaluateMutation.isPending;
  const maxLevels = Math.min(3, Math.max(1, levelsCount));
  const levelOptions = Array.from({ length: maxLevels }, (_, i) => i + 1);
  const stopReleaseTriggered = Boolean(
    lastEvaluation?.evaluations.some((ev) => ev.stop_release_required),
  );

  return (
    <Card className="flex flex-col">
      <CardHeader className="border-b pb-4">
        <CardTitle id={headingId} className="flex items-center gap-2 text-base">
          <PlusCircle className="size-4 text-primary" aria-hidden="true" />
          <span>Nhập điểm QC &amp; Đánh giá Westgard</span>
        </CardTitle>
        <CardDescription>
          Lưu điểm đo (<code className="font-mono text-xs">createMeasurement</code>) và chạy
          động cơ <code className="font-mono text-xs">CALC-003</code> tức thì.
        </CardDescription>
      </CardHeader>

      <CardContent className="flex-1 pt-4">
        <form
          onSubmit={handleSubmit}
          aria-labelledby={headingId}
          className="space-y-4"
        >
          {/* Run date & run index */}
          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2 space-y-1.5">
              <Label htmlFor="iqc-entry-date">
                Ngày chạy <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id="iqc-entry-date"
                name="run_date"
                type="date"
                required
                value={runDate}
                onChange={(e) => setRunDate(e.target.value)}
                disabled={isBusy}
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="iqc-entry-run-index">
                Lượt <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id="iqc-entry-run-index"
                name="run_index"
                type="text"
                inputMode="numeric"
                required
                value={runIndex}
                onChange={(e) => setRunIndex(e.target.value.replace(/[^\d]/g, ""))}
                disabled={isBusy}
              />
            </div>
          </div>

          {/* Lot selector */}
          <div className="space-y-1.5">
            <Label htmlFor="iqc-entry-lot">
              Lô QC <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <select
              id="iqc-entry-lot"
              name="lot_id"
              required
              className={SELECT_CLASS}
              value={lotId}
              onChange={(e) => setLotId(e.target.value)}
              disabled={isBusy || lots.length === 0}
            >
              {lots.length === 0 ? (
                <option value="">Chưa có lô QC</option>
              ) : (
                lots.map((lot) => (
                  <option key={lot.id} value={lot.id}>
                    {lot.lot_code} (HSD {lot.open_expiry_date ?? lot.closed_expiry_date})
                  </option>
                ))
              )}
            </select>
          </div>

          {/* Level selector (2–3 choices -> visible radio buttons) */}
          <fieldset className="space-y-1.5">
            <legend className="text-sm font-medium text-foreground">Mức QC</legend>
            <div className="flex flex-wrap gap-2">
              {levelOptions.map((lvl) => (
                <label
                  key={lvl}
                  className={cn(
                    "inline-flex cursor-pointer items-center gap-2 rounded-md border px-3 py-1.5 text-xs font-medium transition-colors",
                    levelNo === lvl
                      ? "border-primary bg-accent text-accent-foreground"
                      : "bg-background text-foreground hover:bg-muted/60",
                  )}
                >
                  <input
                    type="radio"
                    name="entry_level_no"
                    value={lvl}
                    checked={levelNo === lvl}
                    onChange={() => setLevelNo(lvl)}
                    className="accent-primary"
                    disabled={isBusy}
                  />
                  <span>Mức {lvl}</span>
                </label>
              ))}
            </div>
          </fieldset>

          {/* Active control limit preview or prompt */}
          {activeLimit ? (
            <div className="rounded-md border bg-muted/40 px-3 py-2 text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="text-muted-foreground">Ngưỡng hiệu lực Mức {levelNo}:</span>
                <span className="font-mono font-semibold text-foreground tabular-nums">
                  {roundHalfUp(activeLimit.mean, 2)} ± {roundHalfUp(activeLimit.sd, 2)}{" "}
                  {unit}
                </span>
              </div>
              {previewSdi !== null ? (
                <div className="mt-1 flex items-center justify-between gap-2 border-t pt-1">
                  <span className="text-muted-foreground">SDI dự kiến:</span>
                  <Badge
                    variant={
                      Math.abs(previewSdi) >= 3
                        ? "destructive"
                        : Math.abs(previewSdi) >= 2
                          ? "warning"
                          : "success"
                    }
                    className="font-mono tabular-nums"
                  >
                    {previewSdi >= 0 ? "+" : ""}
                    {roundHalfUp(previewSdi, 2)} SD
                  </Badge>
                </div>
              ) : null}
            </div>
          ) : chain ? (
            <Alert variant="warning">
              <AlertTriangle aria-hidden="true" />
              <AlertTitle>Chưa có ngưỡng kiểm soát (Mức {levelNo})</AlertTitle>
              <AlertDescription className="space-y-2">
                <p>Cần thiết lập Mean / SD hiệu lực cho lô &amp; mức này trước khi lưu điểm đo.</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={onOpenCreateLimit}
                >
                  Thiết lập Mean / SD ngay
                </Button>
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Measured value */}
          <div className="space-y-1.5">
            <Label htmlFor="iqc-entry-value">
              Giá trị đo {unit ? `(${unit})` : ""}{" "}
              <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <Input
              id="iqc-entry-value"
              name="measured_value"
              type="text"
              inputMode="decimal"
              spellCheck={false}
              enterKeyHint="done"
              required
              placeholder={
                activeLimit ? `VD: ${roundHalfUp(activeLimit.mean, 2)}` : "Nhập kết quả QC"
              }
              aria-invalid={fieldError ? "true" : undefined}
              aria-describedby={fieldError ? valueErrorId : undefined}
              value={measuredText}
              onChange={(e) => {
                setMeasuredText(e.target.value);
                if (fieldError) setFieldError(null);
              }}
              disabled={isBusy}
              className="font-mono tabular-nums"
            />
          </div>

          {/* Exclusion checkbox */}
          <div className="space-y-2 rounded-md border border-dashed p-3">
            <div className="flex items-center gap-2">
              <input
                id="iqc-entry-excluded"
                name="is_excluded_from_stats"
                type="checkbox"
                checked={isExcluded}
                onChange={(e) => setIsExcluded(e.target.checked)}
                className="h-4 w-4 rounded border-input accent-primary"
                disabled={isBusy}
              />
              <Label htmlFor="iqc-entry-excluded" className="text-xs font-medium cursor-pointer">
                Loại điểm này khỏi thống kê (vẫn lưu vết kiểm toán)
              </Label>
            </div>
            {isExcluded ? (
              <div className="space-y-1">
                <Label htmlFor="iqc-entry-exclusion-reason" className="text-xs">
                  Lý do loại trừ <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <Input
                  id="iqc-entry-exclusion-reason"
                  name="exclusion_reason"
                  required
                  placeholder="VD: Nhập nhầm mẫu bệnh nhân / bọt khí ống mẫu"
                  value={exclusionReason}
                  onChange={(e) => setExclusionReason(e.target.value)}
                  disabled={isBusy}
                />
              </div>
            ) : null}
          </div>

          {/* Errors */}
          {fieldError ? (
            <p id={valueErrorId} role="alert" className="text-xs font-medium text-destructive">
              {fieldError}
            </p>
          ) : null}

          {apiError ? (
            <Alert variant="destructive">
              <AlertTriangle aria-hidden="true" />
              <AlertTitle>{apiError.code}</AlertTitle>
              <AlertDescription>{apiError.detail}</AlertDescription>
            </Alert>
          ) : null}

          {/* Action buttons */}
          <div className="flex flex-col gap-2 sm:flex-row">
            <Button
              type="submit"
              className="flex-1"
              disabled={isBusy || !chain}
            >
              {submitMutation.isPending ? (
                <>
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                  <span>Đang lưu &amp; đánh giá…</span>
                </>
              ) : (
                <>
                  <PlusCircle className="size-4" aria-hidden="true" />
                  <span>Lưu &amp; Đánh giá Westgard</span>
                </>
              )}
            </Button>

            <Button
              type="button"
              variant="outline"
              onClick={handleEvaluateOnly}
              disabled={isBusy || !chain}
              title="Chạy lại đánh giá Westgard cho ngày và lượt chạy hiện tại"
            >
              {reEvaluateMutation.isPending ? (
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              ) : (
                <Play className="size-3.5" aria-hidden="true" />
              )}
              <span>Đánh giá lượt</span>
            </Button>
          </div>

          {/* Live Westgard evaluation feedback */}
          {lastEvaluation ? (
            <Alert
              variant={
                stopReleaseTriggered
                  ? "destructive"
                  : lastEvaluation.evaluations.some((e) => e.eval_status === "WARNING")
                    ? "warning"
                    : "success"
              }
              role="status"
              aria-live="polite"
            >
              {stopReleaseTriggered ? (
                <ShieldAlert aria-hidden="true" />
              ) : (
                <CheckCircle2 aria-hidden="true" />
              )}
              <AlertTitle>
                {stopReleaseTriggered
                  ? "CẢNH BÁO HARD-LOCK: Yêu cầu chặn trả kết quả bệnh nhân"
                  : `Động cơ ${lastEvaluation.engine_version} đã đánh giá ${lastEvaluation.evaluated} điểm`}
              </AlertTitle>
              <AlertDescription className="mt-1 space-y-1 text-xs">
                {lastEvaluation.evaluations.map((ev) => (
                  <div
                    key={ev.measurement_id}
                    className="flex flex-wrap items-center justify-between gap-2"
                  >
                    <span className="font-mono tabular-nums">
                      Mức {ev.level_no} • SDI {ev.sdi >= 0 ? "+" : ""}
                      {roundHalfUp(ev.sdi, 2)}
                    </span>
                    <span className="font-mono font-semibold">
                      {ev.eval_status}
                      {[...ev.rejections, ...ev.warnings].length > 0
                        ? ` (${[...ev.rejections, ...ev.warnings].join(", ")})`
                        : ""}
                    </span>
                  </div>
                ))}
              </AlertDescription>
            </Alert>
          ) : null}
        </form>
      </CardContent>
    </Card>
  );
}
