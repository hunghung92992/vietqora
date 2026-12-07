import * as React from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, CheckCircle2, Layers, Loader2 } from "lucide-react";

import {
  STEP_TARGET_PRESETS,
  vietnamTodayIso,
} from "@/components/mod003_iqc/constants";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { ApiError, apiClient } from "@/lib/api";
import type { IqcOperationalChainDto, IqcTargetDto } from "@/lib/types";

interface StepTargetDrawerProps {
  open: boolean;
  onClose: () => void;
  chain: IqcOperationalChainDto | null;
  defaultDate?: string;
  onCreated?: (target: IqcTargetDto) => void;
}

function parseLevelsInput(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of raw.split(/[,;\n]+/)) {
    const trimmed = part.trim();
    if (trimmed && !seen.has(trimmed)) {
      seen.add(trimmed);
      out.push(trimmed);
    }
  }
  return out;
}

export function StepTargetDrawer({
  open,
  onClose,
  chain,
  defaultDate,
  onCreated,
}: StepTargetDrawerProps) {
  const queryClient = useQueryClient();
  const isSemiQuant = chain?.data_type === "SEMI_QUANT";
  const presets = isSemiQuant ? STEP_TARGET_PRESETS.SEMI_QUANT : STEP_TARGET_PRESETS.QUAL;

  const [effectiveFrom, setEffectiveFrom] = React.useState(
    () => defaultDate || vietnamTodayIso(),
  );
  const [effectiveTo, setEffectiveTo] = React.useState("");
  const [levelsText, setLevelsText] = React.useState("");
  const [expected, setExpected] = React.useState("");
  const [toleranceSteps, setToleranceSteps] = React.useState<number>(0);
  const [formError, setFormError] = React.useState<string | null>(null);
  const [submitted, setSubmitted] = React.useState(false);
  const submittingRef = React.useRef(false);

  React.useEffect(() => {
    if (!open || !chain) return;
    setFormError(null);
    setSubmitted(false);
    submittingRef.current = false;
    setEffectiveFrom(defaultDate || vietnamTodayIso());
    setEffectiveTo("");
    const existing = chain.target?.step_target;
    if (existing) {
      setLevelsText(existing.levels.join(", "));
      setExpected(existing.expected);
      setToleranceSteps(chain.data_type === "SEMI_QUANT" ? existing.tolerance_steps : 0);
    } else {
      const def = presets[0];
      setLevelsText(def.levels.join(", "));
      setExpected(def.expected);
      setToleranceSteps(def.tolerance_steps);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, chain?.id]);

  const parsedLevels = React.useMemo(() => parseLevelsInput(levelsText), [levelsText]);

  React.useEffect(() => {
    if (parsedLevels.length > 0 && !parsedLevels.includes(expected)) {
      setExpected(parsedLevels[0]);
    }
  }, [parsedLevels, expected]);

  const mutation = useMutation({
    mutationFn: () => {
      if (!chain) throw new Error("Chưa chọn chuỗi nội kiểm.");
      return apiClient.createIqcStepTarget(chain.id, {
        effective_from: effectiveFrom,
        effective_to: effectiveTo.trim() || null,
        target: {
          levels: parsedLevels,
          expected,
          tolerance_steps: isSemiQuant ? toleranceSteps : 0,
        },
      });
    },
    onSuccess: (created) => {
      void queryClient.invalidateQueries({ queryKey: ["mod003-iqc"] });
      onCreated?.(created);
      onClose();
    },
    onError: (err) => {
      setFormError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu mục tiêu theo bậc.",
      );
    },
    onSettled: () => {
      submittingRef.current = false;
    },
  });

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (submittingRef.current || mutation.isPending) return;
    setSubmitted(true);
    setFormError(null);
    if (!effectiveFrom) {
      setFormError("Vui lòng chọn ngày bắt đầu hiệu lực.");
      return;
    }
    if (effectiveTo && effectiveTo < effectiveFrom) {
      setFormError("Ngày kết thúc không được trước ngày bắt đầu hiệu lực.");
      return;
    }
    if (parsedLevels.length < 2 || parsedLevels.length > 32) {
      setFormError("Thang bậc phải có từ 2 đến 32 nhãn khác nhau (ngăn cách bởi dấu phẩy).");
      return;
    }
    if (!parsedLevels.includes(expected)) {
      setFormError("Giá trị đích phải thuộc danh sách bậc đã khai báo.");
      return;
    }
    submittingRef.current = true;
    mutation.mutate();
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="sm"
      preventClose={mutation.isPending}
      title="Thiết lập mục tiêu theo bậc"
      description={
        chain
          ? `${chain.equipment_name} · ${chain.test_code} (${chain.test_name}) · Mức ${chain.level_no} · Lô ${chain.lot_number}`
          : undefined
      }
      badge={
        chain ? (
          <Badge variant={isSemiQuant ? "warning" : "super"}>
            {isSemiQuant ? "Bán định lượng" : "Định tính"}
          </Badge>
        ) : undefined
      }
      footer={
        <>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={mutation.isPending}
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            type="submit"
            form="iqc-step-target-form"
            size="sm"
            disabled={mutation.isPending}
          >
            {mutation.isPending ? (
              <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
            ) : (
              <CheckCircle2 className="size-3.5" aria-hidden="true" />
            )}
            Lưu mục tiêu bậc
          </Button>
        </>
      }
    >
      <form
        id="iqc-step-target-form"
        onSubmit={handleSubmit}
        noValidate
        className="space-y-4"
      >
        {formError ? (
          <Alert variant="destructive">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertDescription>{formError}</AlertDescription>
          </Alert>
        ) : null}

        <div className="space-y-1.5">
          <span className="text-xs font-medium text-muted-foreground">
            Mẫu thang bậc nhanh
          </span>
          <div className="flex flex-wrap gap-1.5">
            {presets.map((preset) => (
              <button
                key={preset.label}
                type="button"
                onClick={() => {
                  setLevelsText(preset.levels.join(", "));
                  setExpected(preset.expected);
                  setToleranceSteps(preset.tolerance_steps);
                  setFormError(null);
                }}
                className="inline-flex items-center gap-1 rounded border border-border bg-secondary px-2 py-1 text-xs font-medium text-foreground transition-colors hover:border-primary/40 hover:bg-accent"
              >
                <Layers className="size-3 text-primary" aria-hidden="true" />
                {preset.label}
              </button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="step-effective-from">
              Hiệu lực từ ngày <span className="text-destructive">*</span>
            </Label>
            <Input
              id="step-effective-from"
              name="effective_from"
              type="date"
              value={effectiveFrom}
              onChange={(e) => {
                setEffectiveFrom(e.target.value);
                setFormError(null);
              }}
              className="tabular-nums"
              required
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="step-effective-to">Đến ngày (tùy chọn)</Label>
            <Input
              id="step-effective-to"
              name="effective_to"
              type="date"
              min={effectiveFrom || undefined}
              value={effectiveTo}
              onChange={(e) => {
                setEffectiveTo(e.target.value);
                setFormError(null);
              }}
              className="tabular-nums"
            />
          </div>
        </div>

        <div className="space-y-1">
          <Label htmlFor="step-levels-input">
            Thứ tự thang bậc (ngăn cách bởi dấu phẩy){" "}
            <span className="text-destructive">*</span>
          </Label>
          <Textarea
            id="step-levels-input"
            name="levels"
            rows={2}
            value={levelsText}
            onChange={(e) => {
              setLevelsText(e.target.value);
              setFormError(null);
            }}
            aria-invalid={submitted && parsedLevels.length < 2 ? "true" : undefined}
            aria-describedby="step-levels-help"
            placeholder="Ví dụ: -, Tr, 1+, 2+, 3+, 4+"
          />
          <p id="step-levels-help" className="text-[11px] text-muted-foreground">
            Đã nhận diện {parsedLevels.length} bậc theo thứ tự từ thấp đến cao.
          </p>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="step-expected-select">
              Bậc đích kỳ vọng <span className="text-destructive">*</span>
            </Label>
            <Select
              id="step-expected-select"
              name="expected"
              value={expected}
              onChange={(e) => {
                setExpected(e.target.value);
                setFormError(null);
              }}
              disabled={parsedLevels.length === 0}
            >
              {parsedLevels.map((lvl) => (
                <option key={lvl} value={lvl}>
                  {lvl}
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1">
            <Label htmlFor="step-tolerance-select">Dung sai chấp nhận</Label>
            <Select
              id="step-tolerance-select"
              name="tolerance_steps"
              value={String(isSemiQuant ? toleranceSteps : 0)}
              onChange={(e) => setToleranceSteps(Number(e.target.value))}
              disabled={!isSemiQuant}
            >
              <option value="0">±0 bậc (khớp chính xác 100%)</option>
              {isSemiQuant ? (
                <option value="1">±1 bậc (lệch tối đa 1 bậc liền kề)</option>
              ) : null}
            </Select>
            {!isSemiQuant ? (
              <p className="text-[11px] text-muted-foreground">
                Xét nghiệm định tính yêu cầu khớp đích tuyệt đối (±0 bậc).
              </p>
            ) : null}
          </div>
        </div>

        {parsedLevels.length >= 2 ? (
          <div className="rounded-md border border-border bg-background p-3">
            <div className="text-[11px] font-semibold text-muted-foreground">
              Xem trước dải chấp nhận trên Step Chart
            </div>
            <div className="mt-2 flex flex-wrap gap-1.5">
              {parsedLevels.map((lvl, idx) => {
                const expectedIdx = parsedLevels.indexOf(expected);
                const tol = isSemiQuant ? toleranceSteps : 0;
                const isTarget = lvl === expected;
                const isAccepted =
                  expectedIdx >= 0 && Math.abs(idx - expectedIdx) <= tol;
                return (
                  <Badge
                    key={lvl}
                    variant={
                      isTarget ? "success" : isAccepted ? "warning" : "outline"
                    }
                  >
                    {idx}. {lvl}
                    {isTarget ? " (Đích)" : ""}
                  </Badge>
                );
              })}
            </div>
          </div>
        ) : null}
      </form>
    </RightDrawer>
  );
}
