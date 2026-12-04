import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Lock, Plus, ShieldCheck, Sparkles } from "lucide-react";

import {
  CONTROL_LIMIT_SOURCE_LABELS,
  WESTGARD_RULES_META,
  formatDateVn,
  formatNum,
} from "@/components/mod003_cat/constants";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { ApiError, apiClient } from "@/lib/api";
import type {
  ControlLimitSource,
  CreateControlLimitRequest,
  CreateIqcChainRequest,
  EquipmentDto,
  IqcChainDto,
  QcLotDto,
  TestCatalogDto,
  UpdateIqcChainRequest,
  WestgardRuleCode,
} from "@/lib/types";

function todayIsoLocal(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

// =============================================================================
// Drawer 1 — Tạo / Sửa Chuỗi Nội kiểm (iqc_chains)
// =============================================================================

interface ChainFormDrawerProps {
  open: boolean;
  onClose: () => void;
  qcLot: QcLotDto | null;
  editingChain: IqcChainDto | null;
  equipmentList: EquipmentDto[];
  testList: TestCatalogDto[];
}

export function ChainFormDrawer({
  open,
  onClose,
  qcLot,
  editingChain,
  equipmentList,
  testList,
}: ChainFormDrawerProps) {
  const queryClient = useQueryClient();
  const isEdit = Boolean(editingChain);

  const [equipmentId, setEquipmentId] = React.useState("");
  const [testId, setTestId] = React.useState("");
  const [levelNo, setLevelNo] = React.useState("1");
  const [methodName, setMethodName] = React.useState("");
  const [isActive, setIsActive] = React.useState(true);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  const lastIdRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    const idChanged = open && (editingChain?.id ?? null) !== lastIdRef.current;
    prevOpenRef.current = open;
    if (!justOpened && !idChanged) return;
    lastIdRef.current = editingChain?.id ?? null;

    setErrorMsg(null);
    if (editingChain) {
      setEquipmentId(editingChain.equipment_id);
      setTestId(editingChain.test_id);
      setLevelNo(String(editingChain.level_no));
      setMethodName(editingChain.method_name ?? "");
      setIsActive(editingChain.is_active);
    } else {
      setEquipmentId(equipmentList[0]?.id ?? "");
      setTestId(testList[0]?.id ?? "");
      const inferredLevel =
        qcLot?.level === "L3" ? "3" : qcLot?.level === "L2" ? "2" : "1";
      setLevelNo(inferredLevel);
      setMethodName("");
      setIsActive(true);
    }
  }, [open, editingChain, qcLot, equipmentList, testList]);

  const saveMutation = useMutation({
    mutationFn: async () => {
      const parsedLevel = Math.min(3, Math.max(1, Number.parseInt(levelNo, 10) || 1));
      if (editingChain) {
        const payload: UpdateIqcChainRequest = {
          level_no: parsedLevel,
          method_name: methodName.trim() || null,
          is_active: isActive,
        };
        return apiClient.updateIqcChain(editingChain.id, payload);
      }
      if (!qcLot) throw new Error("Chưa chọn lô QC.");
      if (!equipmentId) throw new Error("Vui lòng chọn thiết bị.");
      if (!testId) throw new Error("Vui lòng chọn xét nghiệm.");

      const payload: CreateIqcChainRequest = {
        equipment_id: equipmentId,
        test_id: testId,
        qc_lot_id: qcLot.id,
        level_no: parsedLevel,
        method_name: methodName.trim() || null,
        is_active: isActive,
      };
      return apiClient.createIqcChain(payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "chains"] });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "qc-lots"] });
      onClose();
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể lưu chuỗi nội kiểm.");
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="sm"
      title={isEdit ? "Cập nhật Chuỗi Nội kiểm" : `Thêm Chuỗi Nội kiểm · ${qcLot?.lot_number ?? ""}`}
      description="Liên kết 1 thiết bị + 1 xét nghiệm vào lô QC đã chọn."
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Hủy
          </Button>
          <Button
            type="submit"
            form="iqc-chain-form"
            size="sm"
            disabled={saveMutation.isPending}
          >
            {saveMutation.isPending ? "Đang lưu…" : isEdit ? "Lưu thay đổi" : "Tạo Chuỗi"}
          </Button>
        </div>
      }
    >
      <form
        id="iqc-chain-form"
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          setErrorMsg(null);
          saveMutation.mutate();
        }}
      >
        {errorMsg && (
          <div
            role="alert"
            className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            {errorMsg}
          </div>
        )}

        <div className="space-y-1.5">
          <Label htmlFor="chain-eq">Thiết bị thực hiện *</Label>
          <select
            id="chain-eq"
            value={equipmentId}
            disabled={isEdit}
            onChange={(e) => setEquipmentId(e.target.value)}
            className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm disabled:opacity-60"
            required
          >
            <option value="">— Chọn thiết bị —</option>
            {equipmentList.map((eq) => (
              <option key={eq.id} value={eq.id}>
                {eq.code} — {eq.name}
              </option>
            ))}
          </select>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="chain-test">Xét nghiệm *</Label>
          <select
            id="chain-test"
            value={testId}
            disabled={isEdit}
            onChange={(e) => setTestId(e.target.value)}
            className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm disabled:opacity-60"
            required
          >
            <option value="">— Chọn xét nghiệm —</option>
            {testList.map((t) => (
              <option key={t.id} value={t.id}>
                {t.code} — {t.name} {t.unit ? `(${t.unit})` : ""}
              </option>
            ))}
          </select>
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="chain-level">Mức nồng độ (1–3) *</Label>
            <select
              id="chain-level"
              value={levelNo}
              onChange={(e) => setLevelNo(e.target.value)}
              className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm"
            >
              <option value="1">Mức 1 (Level 1)</option>
              <option value="2">Mức 2 (Level 2)</option>
              <option value="3">Mức 3 (Level 3)</option>
            </select>
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="chain-method">Phương pháp đo (tùy chọn)</Label>
            <Input
              id="chain-method"
              value={methodName}
              onChange={(e) => setMethodName(e.target.value)}
              placeholder="VD: Hexokinase, Enzymatic"
            />
          </div>
        </div>

        {isEdit && (
          <label className="flex items-center gap-2 text-xs font-medium text-foreground">
            <input
              type="checkbox"
              checked={isActive}
              onChange={(e) => setIsActive(e.target.checked)}
              className="size-4 accent-primary"
            />
            Chuỗi đang hoạt động
          </label>
        )}
      </form>
    </RightDrawer>
  );
}

// =============================================================================
// Drawer 2 — Lịch sử Mốc CLSI C24 Bất biến (iqc_control_limits)
// =============================================================================

interface ControlLimitsDrawerProps {
  open: boolean;
  onClose: () => void;
  chain: IqcChainDto | null;
  isViewer: boolean;
}

export function ControlLimitsDrawer({
  open,
  onClose,
  chain,
  isViewer,
}: ControlLimitsDrawerProps) {
  const queryClient = useQueryClient();

  const [effectiveFrom, setEffectiveFrom] = React.useState(todayIsoLocal());
  const [targetMean, setTargetMean] = React.useState("");
  const [targetSd, setTargetSd] = React.useState("");
  const [sourceType, setSourceType] = React.useState<ControlLimitSource>("LAB_ESTABLISHED");
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  const lastChainIdRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    const idChanged = open && (chain?.id ?? null) !== lastChainIdRef.current;
    prevOpenRef.current = open;
    if (!justOpened && !idChanged) return;
    lastChainIdRef.current = chain?.id ?? null;

    setErrorMsg(null);
    setEffectiveFrom(todayIsoLocal());
    setTargetMean(chain?.active_limit ? String(chain.active_limit.target_mean) : "");
    setTargetSd(chain?.active_limit ? String(chain.active_limit.target_sd) : "");
    setSourceType("LAB_ESTABLISHED");
  }, [open, chain]);

  const limitsQuery = useQuery({
    queryKey: ["mod003-cat", "control-limits", chain?.id],
    queryFn: () => apiClient.listControlLimits(chain!.id),
    enabled: open && Boolean(chain?.id),
  });

  const createMutation = useMutation({
    mutationFn: async () => {
      if (!chain) throw new Error("Chưa chọn chuỗi IQC.");
      const mean = Number(targetMean.replace(",", "."));
      const sd = Number(targetSd.replace(",", "."));
      if (!Number.isFinite(mean)) throw new Error("Mean mục tiêu không hợp lệ.");
      if (!Number.isFinite(sd) || sd <= 0) throw new Error("SD mục tiêu phải lớn hơn 0.");

      const payload: CreateControlLimitRequest = {
        effective_from: effectiveFrom,
        target_mean: mean,
        target_sd: sd,
        source_type: sourceType,
      };
      return apiClient.createControlLimit(chain.id, payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: ["mod003-cat", "control-limits", chain?.id],
      });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "chains"] });
      setErrorMsg(null);
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể tạo mốc CLSI C24 mới.");
    },
  });

  const suggestion = limitsQuery.data?.clsi_c24_suggestion;
  const items = limitsQuery.data?.items ?? [];
  const dec = chain?.decimal_places ?? 2;

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={`Mốc kiểm soát CLSI C24 · ${chain?.test_code ?? ""}`}
      description={
        chain
          ? `${chain.equipment_code} · Lô ${chain.lot_number} (Mức ${chain.level_no}). Mốc đã có điểm IQC được khóa bất biến — chỉ thêm phiên bản hiệu lực mới.`
          : undefined
      }
      footer={
        <div className="flex items-center justify-end">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Đóng
          </Button>
        </div>
      }
    >
      <div className="space-y-4">
        {/* Gợi ý CLSI C24 (>= 20 điểm PASS) */}
        {suggestion && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-primary/30 bg-primary/5 px-3 py-2.5 text-xs">
            <div className="flex items-start gap-2">
              <Sparkles className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
              <div>
                <div className="font-semibold text-foreground">
                  Gợi ý mốc CLSI C24 ({suggestion.n_points}/{suggestion.min_recommended_n} điểm PASS)
                </div>
                {suggestion.ready ? (
                  <div className="text-muted-foreground tabular-nums">
                    Mean đề xuất: <strong>{formatNum(suggestion.suggested_mean, dec)}</strong> · SD:{" "}
                    <strong>{formatNum(suggestion.suggested_sd, dec + 1)}</strong> · CV%:{" "}
                    <strong>{formatNum(suggestion.suggested_cv_pct, 2)}%</strong>
                  </div>
                ) : (
                  <div className="text-muted-foreground">
                    Cần tích lũy tối thiểu {suggestion.min_recommended_n} điểm IQC đạt để tính mốc chuẩn Lab.
                  </div>
                )}
              </div>
            </div>
            {!isViewer && suggestion.ready && suggestion.suggested_mean !== null && suggestion.suggested_sd !== null && (
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 text-xs"
                onClick={() => {
                  setTargetMean(String(suggestion.suggested_mean));
                  setTargetSd(String(suggestion.suggested_sd));
                  setSourceType("CLSI_C24_SUGGESTED");
                }}
              >
                Áp dụng vào biểu mẫu
              </Button>
            )}
          </div>
        )}

        {/* Biểu mẫu tạo phiên bản mốc hiệu lực mới */}
        {!isViewer && (
          <form
            className="space-y-3 rounded-lg border border-border bg-muted/20 p-3"
            onSubmit={(e) => {
              e.preventDefault();
              setErrorMsg(null);
              createMutation.mutate();
            }}
          >
            <div className="text-xs font-semibold text-foreground">
              Thêm phiên bản mốc kiểm soát hiệu lực mới
            </div>
            {errorMsg && (
              <div
                role="alert"
                className="rounded-md border border-destructive/40 bg-destructive/10 px-2.5 py-1.5 text-xs text-destructive"
              >
                {errorMsg}
              </div>
            )}
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
              <div className="space-y-1">
                <Label htmlFor="lim-eff-from" className="text-xs">
                  Hiệu lực từ *
                </Label>
                <Input
                  id="lim-eff-from"
                  type="date"
                  value={effectiveFrom}
                  onChange={(e) => setEffectiveFrom(e.target.value)}
                  className="h-8 text-xs"
                  required
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="lim-mean" className="text-xs">
                  Mean mục tiêu *
                </Label>
                <Input
                  id="lim-mean"
                  type="number"
                  step="any"
                  value={targetMean}
                  onChange={(e) => setTargetMean(e.target.value)}
                  placeholder="VD: 5.50"
                  className="h-8 text-xs tabular-nums"
                  required
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="lim-sd" className="text-xs">
                  SD mục tiêu (&gt; 0) *
                </Label>
                <Input
                  id="lim-sd"
                  type="number"
                  step="any"
                  value={targetSd}
                  onChange={(e) => setTargetSd(e.target.value)}
                  placeholder="VD: 0.12"
                  className="h-8 text-xs tabular-nums"
                  required
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="lim-source" className="text-xs">
                  Nguồn mốc
                </Label>
                <select
                  id="lim-source"
                  value={sourceType}
                  onChange={(e) => setSourceType(e.target.value as ControlLimitSource)}
                  className="h-8 w-full rounded-md border border-input bg-card px-2 text-xs"
                >
                  {(
                    Object.keys(CONTROL_LIMIT_SOURCE_LABELS) as ControlLimitSource[]
                  ).map((k) => (
                    <option key={k} value={k}>
                      {CONTROL_LIMIT_SOURCE_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
            </div>
            <div className="flex justify-end">
              <Button
                type="submit"
                size="sm"
                className="h-8 gap-1.5 text-xs"
                disabled={createMutation.isPending}
              >
                <Plus className="size-3.5" aria-hidden="true" />
                {createMutation.isPending ? "Đang lưu…" : "Lưu mốc hiệu lực mới"}
              </Button>
            </div>
          </form>
        )}

        {/* Bảng lịch sử các phiên bản mốc kiểm soát */}
        <div className="space-y-2">
          <h3 className="text-xs font-semibold text-foreground">
            Lịch sử mốc kiểm soát ({items.length})
          </h3>
          <div className="overflow-x-auto rounded-md border border-border">
            <table className="w-full border-collapse text-left text-xs">
              <thead>
                <tr className="h-8 border-b border-border bg-muted/40 text-[11px] text-muted-foreground">
                  <th scope="col" className="px-2.5">Hiệu lực</th>
                  <th scope="col" className="px-2.5 text-right">Mean</th>
                  <th scope="col" className="px-2.5 text-right">SD</th>
                  <th scope="col" className="px-2.5 text-right">CV%</th>
                  <th scope="col" className="px-2.5 text-right">±2SD</th>
                  <th scope="col" className="px-2.5">Nguồn</th>
                  <th scope="col" className="px-2.5">Trạng thái</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {limitsQuery.isLoading ? (
                  <tr>
                    <td colSpan={7} className="px-3 py-6 text-center text-muted-foreground">
                      Đang tải lịch sử mốc…
                    </td>
                  </tr>
                ) : limitsQuery.isError ? (
                  <tr>
                    <td colSpan={7} role="alert" className="px-3 py-6 text-center text-destructive">
                      {(limitsQuery.error as Error)?.message || "Không tải được lịch sử mốc CLSI C24."}
                    </td>
                  </tr>
                ) : items.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="px-3 py-6 text-center text-muted-foreground">
                      Chưa thiết lập mốc Mean/SD nào cho chuỗi này.
                    </td>
                  </tr>
                ) : (
                  items.map((lim) => {
                    const isExpiredLimit =
                      !lim.superseded_by_id &&
                      Boolean(lim.effective_to) &&
                      (lim.effective_to as string) < todayIsoLocal();
                    return (
                    <tr key={lim.id} className="h-9">
                      <td className="px-2.5 whitespace-nowrap tabular-nums">
                        {formatDateVn(lim.effective_from)}
                        {lim.effective_to ? ` → ${formatDateVn(lim.effective_to)}` : " → nay"}
                      </td>
                      <td className="px-2.5 text-right font-semibold tabular-nums">
                        {formatNum(lim.target_mean, dec)}
                      </td>
                      <td className="px-2.5 text-right tabular-nums">
                        {formatNum(lim.target_sd, dec + 1)}
                      </td>
                      <td className="px-2.5 text-right tabular-nums">
                        {lim.cv_pct !== null ? `${formatNum(lim.cv_pct, 2)}%` : "—"}
                      </td>
                      <td className="px-2.5 text-right text-muted-foreground tabular-nums whitespace-nowrap">
                        {formatNum(lim.lower_2sd, dec)} – {formatNum(lim.upper_2sd, dec)}
                      </td>
                      <td className="px-2.5 text-muted-foreground">
                        {CONTROL_LIMIT_SOURCE_LABELS[lim.source_type] ?? lim.source_type}
                      </td>
                      <td className="px-2.5 whitespace-nowrap">
                        <div className="flex flex-wrap items-center gap-1">
                          {lim.superseded_by_id ? (
                            <Badge variant="secondary">Đã thay thế</Badge>
                          ) : isExpiredLimit ? (
                            <Badge variant="outline">Hết hiệu lực</Badge>
                          ) : (
                            <Badge variant="success">Đang hiệu lực</Badge>
                          )}
                          {lim.is_locked_by_runs && (
                            <Badge variant="super" className="gap-1">
                              <Lock className="size-2.5" aria-hidden="true" />
                              Khóa ({lim.in_use_runs_count} điểm)
                            </Badge>
                          )}
                        </div>
                      </td>
                    </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </RightDrawer>
  );
}

// =============================================================================
// Drawer 3 — Cấu hình 12 Luật Westgard + 7T + Across-Level + Auto-Sigma
// =============================================================================

interface WestgardConfigDrawerProps {
  open: boolean;
  onClose: () => void;
  chain: IqcChainDto | null;
  isViewer: boolean;
}

const BASIC_PRESET: WestgardRuleCode[] = ["1_2s", "1_3s", "2_2s", "R_4s", "4_1s", "10_x"];
const FULL_PRESET: WestgardRuleCode[] = WESTGARD_RULES_META.map((r) => r.code);

export function WestgardConfigDrawer({
  open,
  onClose,
  chain,
  isViewer,
}: WestgardConfigDrawerProps) {
  const queryClient = useQueryClient();

  const [enabledRules, setEnabledRules] = React.useState<WestgardRuleCode[]>(BASIC_PRESET);
  const [acrossLevel, setAcrossLevel] = React.useState(true);
  const [resetOnLotChange, setResetOnLotChange] = React.useState(true);
  const [autoSigmaMode, setAutoSigmaMode] = React.useState(false);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const configQuery = useQuery({
    queryKey: ["mod003-cat", "westgard", chain?.id],
    queryFn: () => apiClient.getWestgardConfig(chain!.id),
    enabled: open && Boolean(chain?.id),
  });

  const hydratedChainIdRef = React.useRef<string | null>(null);
  React.useEffect(() => {
    if (!open) {
      hydratedChainIdRef.current = null;
      return;
    }
    if (!configQuery.data || !chain) return;
    if (hydratedChainIdRef.current === chain.id) return;
    hydratedChainIdRef.current = chain.id;
    setEnabledRules(configQuery.data.enabled_rules);
    setAcrossLevel(configQuery.data.across_level_enabled);
    setResetOnLotChange(configQuery.data.reset_on_lot_change);
    setAutoSigmaMode(configQuery.data.auto_sigma_mode);
    setErrorMsg(null);
  }, [open, chain, configQuery.data]);

  const isConfigReady = configQuery.isSuccess && hydratedChainIdRef.current === chain?.id;

  const saveMutation = useMutation({
    mutationFn: async () => {
      if (!chain) throw new Error("Chưa chọn chuỗi IQC.");
      if (enabledRules.length === 0) {
        throw new Error("Vui lòng chọn ít nhất 1 quy tắc Westgard.");
      }
      return apiClient.upsertWestgardConfig(chain.id, {
        enabled_rules: enabledRules,
        across_level_enabled: acrossLevel,
        reset_on_lot_change: resetOnLotChange,
        auto_sigma_mode: autoSigmaMode,
      });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "westgard", chain?.id] });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "chains"] });
      onClose();
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể lưu cấu hình Westgard.");
    },
  });

  function toggleRule(code: WestgardRuleCode) {
    setEnabledRules((prev) =>
      prev.includes(code) ? prev.filter((r) => r !== code) : [...prev, code],
    );
  }

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={`Cấu hình Luật Westgard · ${chain?.test_code ?? ""}`}
      description={
        chain
          ? `${chain.equipment_code} · Lô ${chain.lot_number} (Mức ${chain.level_no})`
          : undefined
      }
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            {isViewer ? "Đóng" : "Hủy"}
          </Button>
          {!isViewer && (
            <Button
              type="button"
              size="sm"
              className="gap-1.5"
              disabled={
                saveMutation.isPending ||
                configQuery.isPending ||
                configQuery.isError ||
                !isConfigReady
              }
              onClick={() => {
                setErrorMsg(null);
                saveMutation.mutate();
              }}
            >
              <ShieldCheck className="size-3.5" aria-hidden="true" />
              {saveMutation.isPending ? "Đang lưu…" : "Lưu cấu hình Westgard"}
            </Button>
          )}
        </div>
      }
    >
      <div className="space-y-4">
        {configQuery.isPending && (
          <div className="rounded-md border border-border bg-muted/30 px-3 py-4 text-center text-xs text-muted-foreground">
            Đang tải cấu hình luật Westgard hiện tại của chuỗi…
          </div>
        )}

        {configQuery.isError && (
          <div
            role="alert"
            className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-3 text-xs text-destructive"
          >
            {(configQuery.error as Error)?.message ||
              "Không tải được cấu hình luật Westgard. Vui lòng đóng và thử lại."}
          </div>
        )}

        {errorMsg && (
          <div
            role="alert"
            className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            {errorMsg}
          </div>
        )}

        {!isViewer && (
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium text-muted-foreground">Bộ luật nhanh:</span>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-7 text-xs"
              onClick={() => setEnabledRules(["1_2s", "1_3s"])}
            >
              Tối thiểu (6σ: 1-2s, 1-3s)
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-7 text-xs"
              onClick={() => setEnabledRules(BASIC_PRESET)}
            >
              Chuẩn đa quy tắc (6 luật)
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-7 text-xs"
              onClick={() => setEnabledRules(FULL_PRESET)}
            >
              Đầy đủ 12 luật + 7T
            </Button>
          </div>
        )}

        {/* Lưới 13 quy tắc (12 chuẩn + 7T) */}
        <div className="grid gap-2 sm:grid-cols-2">
          {WESTGARD_RULES_META.map((rule) => {
            const checked = enabledRules.includes(rule.code);
            return (
              <label
                key={rule.code}
                className={`flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 text-xs transition-colors ${
                  checked
                    ? "border-primary bg-primary/5"
                    : "border-border bg-card hover:bg-muted/30"
                } ${isViewer ? "cursor-default" : ""}`}
              >
                <input
                  type="checkbox"
                  checked={checked}
                  disabled={isViewer}
                  onChange={() => toggleRule(rule.code)}
                  className="mt-0.5 size-4 accent-primary"
                />
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono font-bold text-foreground">
                      {rule.label}
                    </span>
                    <Badge
                      variant={rule.severity === "WARNING" ? "warning" : "destructive"}
                      className="text-[10px]"
                    >
                      {rule.severity === "WARNING" ? "Cảnh báo" : "Từ chối"}
                    </Badge>
                  </div>
                  <p className="text-[11px] leading-snug text-muted-foreground">
                    {rule.description}
                  </p>
                </div>
              </label>
            );
          })}
        </div>

        {/* Tùy chọn nâng cao */}
        <div className="space-y-2.5 rounded-lg border border-border bg-muted/20 p-3 text-xs">
          <label className="flex items-start gap-2.5">
            <input
              type="checkbox"
              checked={acrossLevel}
              disabled={isViewer}
              onChange={(e) => setAcrossLevel(e.target.checked)}
              className="mt-0.5 size-4 accent-primary"
            />
            <div>
              <div className="font-semibold text-foreground">
                Đánh giá liên mức (Across-Level)
              </div>
              <div className="text-[11px] text-muted-foreground">
                Áp dụng luật 2-2s, R-4s và 4-1s trên cả các mức L1/L2/L3 chạy cùng phiên.
              </div>
            </div>
          </label>

          <label className="flex items-start gap-2.5">
            <input
              type="checkbox"
              checked={resetOnLotChange}
              disabled={isViewer}
              onChange={(e) => setResetOnLotChange(e.target.checked)}
              className="mt-0.5 size-4 accent-primary"
            />
            <div>
              <div className="font-semibold text-foreground">
                Tự động đặt lại chuỗi đếm khi đổi lô QC
              </div>
              <div className="text-[11px] text-muted-foreground">
                Không nối các luật liên tiếp (4-1s, 10-x, 7T) vắt ngang hai lô vật liệu khác nhau.
              </div>
            </div>
          </label>

          <label className="flex items-start gap-2.5">
            <input
              type="checkbox"
              checked={autoSigmaMode}
              disabled={isViewer}
              onChange={(e) => setAutoSigmaMode(e.target.checked)}
              className="mt-0.5 size-4 accent-primary"
            />
            <div>
              <div className="font-semibold text-foreground">
                Tự động đề xuất quy tắc theo Westgard Sigma (Auto-Sigma)
              </div>
              <div className="text-[11px] text-muted-foreground">
                Gợi ý bộ luật tối ưu dựa trên chỉ số Six Sigma (TEa%, Bias%, CV%) của chuỗi.
              </div>
            </div>
          </label>
        </div>
      </div>
    </RightDrawer>
  );
}
