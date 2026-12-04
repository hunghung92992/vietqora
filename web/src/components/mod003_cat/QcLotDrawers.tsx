import * as React from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ArrowRight, CheckCircle2, Copy } from "lucide-react";

import {
  DEPARTMENT_OPTIONS,
  QC_LEVEL_LABELS,
  formatNum,
  parseTrialValuesDetailed,
} from "@/components/mod003_cat/constants";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { ApiError, apiClient } from "@/lib/api";
import type {
  CloneChainTrialInput,
  CloneQcLotRequest,
  CloneQcLotResponse,
  CreateQcLotRequest,
  IqcChainDto,
  QcLevelCode,
  QcLotDto,
  UpdateQcLotRequest,
} from "@/lib/types";

// =============================================================================
// Drawer 1 — Tạo / Sửa Lô QC
// =============================================================================

interface QcLotFormDrawerProps {
  open: boolean;
  onClose: () => void;
  editingLot: QcLotDto | null;
  onSaved?: (lot: QcLotDto) => void;
}

export function QcLotFormDrawer({
  open,
  onClose,
  editingLot,
  onSaved,
}: QcLotFormDrawerProps) {
  const queryClient = useQueryClient();
  const isEdit = Boolean(editingLot);

  const [lotNumber, setLotNumber] = React.useState("");
  const [name, setName] = React.useState("");
  const [department, setDepartment] = React.useState("BIOCHEMISTRY");
  const [manufacturer, setManufacturer] = React.useState("");
  const [level, setLevel] = React.useState<QcLevelCode>("L1");
  const [closedExpiry, setClosedExpiry] = React.useState("");
  const [openDate, setOpenDate] = React.useState("");
  const [openExpiry, setOpenExpiry] = React.useState("");
  const [isActive, setIsActive] = React.useState(true);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  const lastIdRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    const idChanged = open && (editingLot?.id ?? null) !== lastIdRef.current;
    prevOpenRef.current = open;
    if (!justOpened && !idChanged) return;
    lastIdRef.current = editingLot?.id ?? null;

    setErrorMsg(null);
    if (editingLot) {
      setLotNumber(editingLot.lot_number);
      setName(editingLot.name);
      setDepartment(editingLot.department);
      setManufacturer(editingLot.manufacturer ?? "");
      setLevel(editingLot.level);
      setClosedExpiry(editingLot.closed_expiry_date);
      setOpenDate(editingLot.open_date ?? "");
      setOpenExpiry(editingLot.open_expiry_date ?? "");
      setIsActive(editingLot.is_active);
    } else {
      setLotNumber("");
      setName("");
      setDepartment("BIOCHEMISTRY");
      setManufacturer("");
      setLevel("L1");
      setClosedExpiry("");
      setOpenDate("");
      setOpenExpiry("");
      setIsActive(true);
    }
  }, [open, editingLot]);

  const saveMutation = useMutation({
    mutationFn: async () => {
      if (!name.trim()) throw new Error("Vui lòng nhập tên lô QC.");
      if (!closedExpiry) throw new Error("Vui lòng chọn hạn dùng đóng nắp.");

      if (editingLot) {
        const payload: UpdateQcLotRequest = {
          name: name.trim(),
          department,
          manufacturer: manufacturer.trim() || null,
          level,
          closed_expiry_date: closedExpiry,
          open_date: openDate || null,
          open_expiry_date: openExpiry || null,
          is_active: isActive,
        };
        return apiClient.updateQcLot(editingLot.id, payload);
      }

      if (!lotNumber.trim()) throw new Error("Vui lòng nhập số lô QC.");
      const payload: CreateQcLotRequest = {
        lot_number: lotNumber.trim(),
        name: name.trim(),
        department,
        manufacturer: manufacturer.trim() || null,
        level,
        closed_expiry_date: closedExpiry,
        open_date: openDate || null,
        open_expiry_date: openExpiry || null,
        is_active: isActive,
      };
      return apiClient.createQcLot(payload);
    },
    onSuccess: (lot) => {
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "qc-lots"] });
      onSaved?.(lot);
      onClose();
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể lưu lô QC.");
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="sm"
      title={isEdit ? `Cập nhật Lô QC · ${editingLot?.lot_number}` : "Thêm Lô QC mới"}
      description="Khai báo vật liệu nội kiểm độc lập hoặc chỉnh sửa hạn mở nắp."
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Hủy
          </Button>
          <Button
            type="submit"
            form="qc-lot-form"
            size="sm"
            disabled={saveMutation.isPending}
          >
            {saveMutation.isPending ? "Đang lưu…" : isEdit ? "Lưu thay đổi" : "Tạo Lô QC"}
          </Button>
        </div>
      }
    >
      <form
        id="qc-lot-form"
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

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="qclot-num">Số Lô (Lot Number) *</Label>
            <Input
              id="qclot-num"
              value={lotNumber}
              onChange={(e) => setLotNumber(e.target.value)}
              disabled={isEdit}
              placeholder="VD: QC-SH-2601"
              required
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="qclot-level">Mức nồng độ *</Label>
            <select
              id="qclot-level"
              value={level}
              onChange={(e) => setLevel(e.target.value as QcLevelCode)}
              className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm"
            >
              {(["L1", "L2", "L3"] as QcLevelCode[]).map((lv) => (
                <option key={lv} value={lv}>
                  {QC_LEVEL_LABELS[lv]}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="qclot-name">Tên vật liệu QC *</Label>
          <Input
            id="qclot-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="VD: Bio-Rad Lyphochek Assayed Chemistry L1"
            required
          />
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="qclot-dept">Khoa / Bộ phận *</Label>
            <select
              id="qclot-dept"
              value={department}
              onChange={(e) => setDepartment(e.target.value)}
              className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm"
            >
              {DEPARTMENT_OPTIONS.map((d) => (
                <option key={d.value} value={d.value}>
                  {d.label}
                </option>
              ))}
            </select>
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="qclot-mfg">Hãng sản xuất</Label>
            <Input
              id="qclot-mfg"
              value={manufacturer}
              onChange={(e) => setManufacturer(e.target.value)}
              placeholder="VD: Bio-Rad, Randox, Roche"
            />
          </div>
        </div>

        <div className="grid gap-3 rounded-md border border-border bg-muted/20 p-3 sm:grid-cols-3">
          <div className="space-y-1.5">
            <Label htmlFor="qclot-exp">HSD đóng nắp *</Label>
            <Input
              id="qclot-exp"
              type="date"
              value={closedExpiry}
              onChange={(e) => setClosedExpiry(e.target.value)}
              required
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="qclot-open">Ngày mở nắp</Label>
            <Input
              id="qclot-open"
              type="date"
              value={openDate}
              onChange={(e) => setOpenDate(e.target.value)}
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="qclot-open-exp">HSD sau mở nắp</Label>
            <Input
              id="qclot-open-exp"
              type="date"
              value={openExpiry}
              onChange={(e) => setOpenExpiry(e.target.value)}
            />
          </div>
        </div>

        {isEdit && (
          <label className="flex items-center gap-2 text-xs font-medium text-foreground">
            <input
              type="checkbox"
              checked={isActive}
              onChange={(e) => setIsActive(e.target.checked)}
              className="size-4 rounded border-input accent-primary"
            />
            Đang sử dụng (Hiển thị trên màn hình chạy IQC)
          </label>
        )}
      </form>
    </RightDrawer>
  );
}

// =============================================================================
// Drawer 2 — Clone Lô QC sang Lô mới (%Bias EP26-A + Lọc ngoại lai 3SD)
// =============================================================================

interface CloneQcLotDrawerProps {
  open: boolean;
  onClose: () => void;
  sourceLot: QcLotDto | null;
  sourceChains: IqcChainDto[];
  onCloned: (newLot: QcLotDto) => void;
}

export function CloneQcLotDrawer({
  open,
  onClose,
  sourceLot,
  sourceChains,
  onCloned,
}: CloneQcLotDrawerProps) {
  const queryClient = useQueryClient();

  const [newLotNumber, setNewLotNumber] = React.useState("");
  const [newName, setNewName] = React.useState("");
  const [closedExpiry, setClosedExpiry] = React.useState("");
  const [manufacturer, setManufacturer] = React.useState("");
  const [copyChains, setCopyChains] = React.useState(true);
  const [copyWestgard, setCopyWestgard] = React.useState(true);
  const [filterOutliers3sd, setFilterOutliers3sd] = React.useState(true);
  const [createDraftLimit, setCreateDraftLimit] = React.useState(true);
  const [trialInputs, setTrialInputs] = React.useState<Record<string, string>>({});
  const [cloneResult, setCloneResult] = React.useState<CloneQcLotResponse | null>(null);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  const lastLotIdRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    const lotChanged = open && (sourceLot?.id ?? null) !== lastLotIdRef.current;
    prevOpenRef.current = open;
    if (!justOpened && !lotChanged) return;
    lastLotIdRef.current = sourceLot?.id ?? null;

    setErrorMsg(null);
    setCloneResult(null);
    setTrialInputs({});
    if (sourceLot) {
      setNewLotNumber(`${sourceLot.lot_number}-NEW`);
      setNewName(sourceLot.name);
      setClosedExpiry(sourceLot.closed_expiry_date);
      setManufacturer(sourceLot.manufacturer ?? "");
      setCopyChains(true);
      setCopyWestgard(true);
      setFilterOutliers3sd(true);
      setCreateDraftLimit(true);
    }
  }, [open, sourceLot]);

  const activeChainsCount = React.useMemo(
    () => sourceChains.filter((c) => c.is_active).length,
    [sourceChains],
  );

  const quantChains = React.useMemo(
    () => sourceChains.filter((c) => c.is_active && c.data_type === "QUANT"),
    [sourceChains],
  );

  const cloneMutation = useMutation({
    mutationFn: async () => {
      if (!sourceLot) throw new Error("Chưa chọn lô QC nguồn.");
      if (!newLotNumber.trim()) throw new Error("Vui lòng nhập số lô mới.");
      if (!closedExpiry) throw new Error("Vui lòng chọn hạn dùng đóng nắp của lô mới.");

      const trialRuns: CloneChainTrialInput[] = [];
      if (copyChains) {
        for (const ch of quantChains) {
          const raw = trialInputs[ch.id] ?? "";
          if (!raw.trim()) continue;
          const { values, invalidTokens } = parseTrialValuesDetailed(raw);
          if (invalidTokens.length > 0) {
            throw new Error(
              `Chuỗi ${ch.test_code} (${ch.equipment_code}) có giá trị không hợp lệ: ${invalidTokens.slice(0, 3).join(", ")}. Vui lòng kiểm tra lại.`,
            );
          }
          if (values.length < 2) {
            throw new Error(
              `Chuỗi ${ch.test_code} (${ch.equipment_code}) cần tối thiểu 2 giá trị chạy thử hợp lệ để tính Mean/SD và %Bias EP26-A.`,
            );
          }
          trialRuns.push({
            source_chain_id: ch.id,
            values,
            filter_outliers_3sd: filterOutliers3sd,
            create_draft_limit: createDraftLimit,
          });
        }
      }

      const payload: CloneQcLotRequest = {
        new_lot_number: newLotNumber.trim(),
        new_name: newName.trim() || undefined,
        closed_expiry_date: closedExpiry,
        manufacturer: manufacturer.trim() || undefined,
        copy_chains: copyChains,
        copy_westgard_configs: copyWestgard,
        trial_runs: trialRuns,
      };
      return apiClient.cloneQcLot(sourceLot.id, payload);
    },
    onSuccess: (res) => {
      setCloneResult(res);
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "qc-lots"] });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "chains"] });
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể thực hiện Clone Lô QC.");
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={`Clone Lô QC · ${sourceLot?.lot_number ?? ""}`}
      description="Sao chép chuỗi IQC, bộ luật Westgard và kiểm tra chuyển lô (%Bias EP26-A)."
      footer={
        cloneResult ? (
          <div className="flex items-center justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={onClose}>
              Đóng
            </Button>
            <Button
              type="button"
              size="sm"
              className="gap-1.5"
              onClick={() => {
                onCloned(cloneResult.new_lot);
                onClose();
              }}
            >
              Chuyển tới Lô mới ({cloneResult.new_lot.lot_number})
              <ArrowRight className="size-3.5" aria-hidden="true" />
            </Button>
          </div>
        ) : (
          <div className="flex items-center justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={onClose}>
              Hủy
            </Button>
            <Button
              type="submit"
              form="clone-qc-lot-form"
              size="sm"
              className="gap-1.5"
              disabled={cloneMutation.isPending}
            >
              <Copy className="size-3.5" aria-hidden="true" />
              {cloneMutation.isPending ? "Đang xử lý Clone…" : "Xác nhận Clone Lô"}
            </Button>
          </div>
        )
      }
    >
      {cloneResult ? (
        <div className="space-y-4">
          <div className="flex items-start gap-2.5 rounded-lg border border-success/40 bg-success/10 p-3 text-xs text-foreground">
            <CheckCircle2 className="mt-0.5 size-4 shrink-0 text-success" aria-hidden="true" />
            <div className="space-y-1">
              <div className="font-semibold">
                Đã tạo thành công lô QC mới: <span className="font-mono">{cloneResult.new_lot.lot_number}</span>
              </div>
              <div className="text-muted-foreground">
                Kế thừa <strong className="tabular-nums">{cloneResult.cloned_chains_count}</strong> chuỗi nội kiểm
                {" · "}
                <strong className="tabular-nums">{cloneResult.cloned_westgard_count}</strong> cấu hình luật Westgard.
              </div>
            </div>
          </div>

          {cloneResult.ep26a_summaries.length > 0 && (
            <div className="space-y-2">
              <h3 className="text-xs font-semibold text-foreground">
                Kết quả kiểm tra chuyển lô (%Bias EP26-A)
              </h3>
              <div className="overflow-x-auto rounded-md border border-border">
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="h-8 border-b border-border bg-muted/40 text-[11px] text-muted-foreground">
                      <th scope="col" className="px-2.5">Xét nghiệm</th>
                      <th scope="col" className="px-2.5 text-right">N dùng / Vào</th>
                      <th scope="col" className="px-2.5 text-right">Mean cũ</th>
                      <th scope="col" className="px-2.5 text-right">Mean mới</th>
                      <th scope="col" className="px-2.5 text-right">SD / CV%</th>
                      <th scope="col" className="px-2.5 text-right">%Bias EP26-A</th>
                      <th scope="col" className="px-2.5">Mốc dự thảo</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {cloneResult.ep26a_summaries.map((s) => (
                      <tr key={s.new_chain_id} className="h-9">
                        <td className="px-2.5 font-medium">
                          <span className="font-mono font-semibold">{s.test_code}</span>{" "}
                          <span className="text-muted-foreground">{s.test_name}</span>
                        </td>
                        <td className="px-2.5 text-right tabular-nums">
                          {s.n_used}/{s.n_input}
                          {s.outliers_removed > 0 && (
                            <span className="ml-1 text-[10px] text-warning">
                              (-{s.outliers_removed} &gt;3SD)
                            </span>
                          )}
                        </td>
                        <td className="px-2.5 text-right tabular-nums">
                          {formatNum(s.old_mean, 3)}
                        </td>
                        <td className="px-2.5 text-right font-semibold tabular-nums">
                          {formatNum(s.new_mean, 3)}
                        </td>
                        <td className="px-2.5 text-right tabular-nums">
                          {formatNum(s.new_sd, 3)} ({formatNum(s.new_cv_pct, 2)}%)
                        </td>
                        <td className="px-2.5 text-right font-semibold tabular-nums">
                          {s.bias_pct !== null ? `${s.bias_pct >= 0 ? "+" : ""}${formatNum(s.bias_pct, 2)}%` : "—"}
                        </td>
                        <td className="px-2.5">
                          <Badge variant={s.created_limit_id ? "success" : "secondary"}>
                            {s.created_limit_id ? "Đã tạo mốc" : "Chưa tạo"}
                          </Badge>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </div>
      ) : (
        <form
          id="clone-qc-lot-form"
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            setErrorMsg(null);
            cloneMutation.mutate();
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

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="clone-lot-num">Số Lô QC mới *</Label>
              <Input
                id="clone-lot-num"
                value={newLotNumber}
                onChange={(e) => setNewLotNumber(e.target.value)}
                required
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="clone-lot-exp">HSD đóng nắp lô mới *</Label>
              <Input
                id="clone-lot-exp"
                type="date"
                value={closedExpiry}
                onChange={(e) => setClosedExpiry(e.target.value)}
                required
              />
            </div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="clone-lot-name">Tên vật liệu lô mới</Label>
              <Input
                id="clone-lot-name"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="clone-lot-mfg">Hãng sản xuất</Label>
              <Input
                id="clone-lot-mfg"
                value={manufacturer}
                onChange={(e) => setManufacturer(e.target.value)}
              />
            </div>
          </div>

          <div className="flex flex-wrap gap-4 rounded-md border border-border bg-muted/20 p-3 text-xs">
            <label className="flex items-center gap-2 font-medium">
              <input
                type="checkbox"
                checked={copyChains}
                onChange={(e) => setCopyChains(e.target.checked)}
                className="size-4 accent-primary"
              />
              Kế thừa {activeChainsCount} chuỗi nội kiểm đang hoạt động
            </label>
            <label className="flex items-center gap-2 font-medium">
              <input
                type="checkbox"
                checked={copyWestgard}
                disabled={!copyChains}
                onChange={(e) => setCopyWestgard(e.target.checked)}
                className="size-4 accent-primary"
              />
              Kế thừa cấu hình luật Westgard
            </label>
          </div>

          {copyChains && quantChains.length > 0 && (
            <div className="space-y-3 rounded-md border border-border p-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-xs font-semibold text-foreground">
                    Dữ liệu chạy thử song song chuyển lô (EP26-A — tùy chọn)
                  </h3>
                  <p className="text-[11px] text-muted-foreground">
                    Dán các giá trị đo thử (cách nhau bằng khoảng trắng, dấu phẩy hoặc xuống dòng) để tự tính Mean/SD mới và %Bias so với lô cũ.
                  </p>
                </div>
                <div className="flex flex-wrap gap-3 text-[11px]">
                  <label className="flex items-center gap-1.5">
                    <input
                      type="checkbox"
                      checked={filterOutliers3sd}
                      onChange={(e) => setFilterOutliers3sd(e.target.checked)}
                      className="size-3.5 accent-primary"
                    />
                    Lọc ngoại lai &gt;3SD
                  </label>
                  <label className="flex items-center gap-1.5">
                    <input
                      type="checkbox"
                      checked={createDraftLimit}
                      onChange={(e) => setCreateDraftLimit(e.target.checked)}
                      className="size-3.5 accent-primary"
                    />
                    Tự tạo mốc dự thảo
                  </label>
                </div>
              </div>

              <div className="space-y-2.5">
                {quantChains.map((ch) => {
                  const valText = trialInputs[ch.id] ?? "";
                  const { values: parsedVals, invalidTokens } =
                    parseTrialValuesDetailed(valText);
                  return (
                    <div
                      key={ch.id}
                      className="space-y-1 rounded-md border border-border bg-muted/15 p-2.5"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                        <span className="font-semibold">
                          <span className="font-mono">{ch.test_code}</span> · {ch.test_name}{" "}
                          <span className="font-normal text-muted-foreground">
                            ({ch.equipment_code} · Mức {ch.level_no})
                          </span>
                        </span>
                        <span className="text-[11px] text-muted-foreground tabular-nums">
                          Mean cũ:{" "}
                          <strong>
                            {ch.active_limit ? formatNum(ch.active_limit.target_mean, 2) : "—"}
                          </strong>
                          {parsedVals.length > 0 && ` · Đã nhận ${parsedVals.length} giá trị`}
                          {invalidTokens.length > 0 && (
                            <span className="ml-1 font-semibold text-destructive">
                              · {invalidTokens.length} lỗi định dạng
                            </span>
                          )}
                        </span>
                      </div>
                      <textarea
                        rows={2}
                        value={valText}
                        onChange={(e) =>
                          setTrialInputs((prev) => ({ ...prev, [ch.id]: e.target.value }))
                        }
                        placeholder="VD: 5.48 5.52 5.49 5.55 5.51 5.50…"
                        className="w-full rounded-md border border-input bg-card px-2.5 py-1.5 font-mono text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        aria-label={`Giá trị chạy thử EP26-A cho ${ch.test_code}`}
                      />
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </form>
      )}
    </RightDrawer>
  );
}
