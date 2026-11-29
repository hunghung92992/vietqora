import * as React from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Layers, Loader2, PackagePlus, Sliders } from "lucide-react";

import { todayIsoDate } from "@/components/iqc/iqc-helpers";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";
import {
  ApiError,
  apiClient,
  type IqcAnalyteDto,
  type IqcChainDto,
  type IqcInstrumentDto,
  type IqcLotDto,
  type IqcMaterialDto,
  type IqcMethodDto,
} from "@/lib/api";
import { cn } from "@/lib/utils";

export type QuickCreateTab = "lot" | "chain" | "limit";

export interface QuickCreateModalProps {
  open: boolean;
  initialTab: QuickCreateTab;
  onClose: () => void;
  analytes: IqcAnalyteDto[];
  instruments: IqcInstrumentDto[];
  methods: IqcMethodDto[];
  materials: IqcMaterialDto[];
  lots: IqcLotDto[];
  selectedChain: IqcChainDto | null;
  selectedLotId: string;
  onCreatedLot?: (lot: IqcLotDto) => void;
  onCreatedChain?: (chain: IqcChainDto) => void;
}

const SELECT_CLASS =
  "flex h-9 w-full rounded-md border border-input bg-card px-3 py-1 text-sm shadow-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

export function QuickCreateModal({
  open,
  initialTab,
  onClose,
  analytes,
  instruments,
  methods,
  materials,
  lots,
  selectedChain,
  selectedLotId,
  onCreatedLot,
  onCreatedChain,
}: QuickCreateModalProps) {
  const queryClient = useQueryClient();
  const [tab, setTab] = React.useState<QuickCreateTab>(initialTab);
  const [successMsg, setSuccessMsg] = React.useState<string | null>(null);
  const [validationError, setValidationError] = React.useState<string | null>(null);

  // Lot form state
  const [lotMaterialId, setLotMaterialId] = React.useState("");
  const [lotCode, setLotCode] = React.useState("");
  const [closedExpiry, setClosedExpiry] = React.useState("");
  const [openExpiry, setOpenExpiry] = React.useState("");

  // Chain form state
  const [chainAnalyteId, setChainAnalyteId] = React.useState("");
  const [chainInstrumentId, setChainInstrumentId] = React.useState("");
  const [chainMethodId, setChainMethodId] = React.useState("");
  const [chainMaterialId, setChainMaterialId] = React.useState("");
  const [displayColor, setDisplayColor] = React.useState("#0284c7");

  // Control limit form state
  const [limitLotId, setLimitLotId] = React.useState("");
  const [limitLevel, setLimitLevel] = React.useState(1);
  const [limitMean, setLimitMean] = React.useState("");
  const [limitSd, setLimitSd] = React.useState("");
  const [limitMfgMean, setLimitMfgMean] = React.useState("");
  const [limitEffectiveFrom, setLimitEffectiveFrom] = React.useState(todayIsoDate());

  React.useEffect(() => {
    if (!open) return;
    setTab(initialTab);
    setSuccessMsg(null);
    setValidationError(null);

    if (!lotMaterialId && materials[0]) {
      setLotMaterialId(selectedChain?.qc_material_id ?? materials[0].id);
    }
    if (!chainAnalyteId && analytes[0]) setChainAnalyteId(analytes[0].id);
    if (!chainInstrumentId && instruments[0]) setChainInstrumentId(instruments[0].id);
    if (!chainMethodId && methods[0]) setChainMethodId(methods[0].id);
    if (!chainMaterialId && materials[0]) setChainMaterialId(materials[0].id);
    setLimitLotId(selectedLotId || lots[0]?.id || "");
  }, [
    open,
    initialTab,
    analytes,
    instruments,
    methods,
    materials,
    lots,
    selectedChain,
    selectedLotId,
    lotMaterialId,
    chainAnalyteId,
    chainInstrumentId,
    chainMethodId,
    chainMaterialId,
  ]);

  const createLotMutation = useMutation({
    mutationFn: apiClient.createIqcLot,
    onSuccess: (created) => {
      queryClient.invalidateQueries({ queryKey: ["iqc-lots"] });
      setSuccessMsg(`Đã tạo lô QC "${created.lot_code}" thành công.`);
      setLotCode("");
      setOpenExpiry("");
      onCreatedLot?.(created);
    },
  });

  const createChainMutation = useMutation({
    mutationFn: apiClient.createIqcChain,
    onSuccess: (created) => {
      queryClient.invalidateQueries({ queryKey: ["iqc-chains"] });
      setSuccessMsg("Đã tạo chuỗi QC mới thành công.");
      onCreatedChain?.(created);
    },
  });

  const createLimitMutation = useMutation({
    mutationFn: ({ chainId, body }: { chainId: string; body: Parameters<typeof apiClient.createControlLimit>[1] }) =>
      apiClient.createControlLimit(chainId, body),
    onSuccess: (created) => {
      queryClient.invalidateQueries({ queryKey: ["iqc-control-limits"] });
      setSuccessMsg(
        `Đã thiết lập ngưỡng Mức ${created.level_no} (Mean ${created.mean}, SD ${created.sd}) hiệu lực từ ${created.effective_from}.`,
      );
      setLimitMean("");
      setLimitSd("");
      setLimitMfgMean("");
    },
  });

  const activeError =
    validationError ||
    (createLotMutation.error instanceof ApiError ? createLotMutation.error.detail : null) ||
    (createChainMutation.error instanceof ApiError ? createChainMutation.error.detail : null) ||
    (createLimitMutation.error instanceof ApiError ? createLimitMutation.error.detail : null);

  const handleCreateLot = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setValidationError(null);
    setSuccessMsg(null);

    if (!lotMaterialId) {
      setValidationError("Vui lòng chọn vật liệu QC.");
      return;
    }
    if (!lotCode.trim()) {
      setValidationError("Vui lòng nhập mã lô QC.");
      return;
    }
    if (!closedExpiry) {
      setValidationError("Vui lòng chọn hạn sử dụng đóng nắp (Closed Expiry).");
      return;
    }

    createLotMutation.mutate({
      qc_material_id: lotMaterialId,
      lot_code: lotCode.trim(),
      closed_expiry_date: closedExpiry,
      open_expiry_date: openExpiry || undefined,
    });
  };

  const handleCreateChain = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setValidationError(null);
    setSuccessMsg(null);

    const analyte = analytes.find((a) => a.id === chainAnalyteId);
    const instrument = instruments.find((i) => i.id === chainInstrumentId);
    const labId = analyte?.lab_id ?? instrument?.lab_id ?? selectedChain?.lab_id;

    if (!labId || !chainAnalyteId || !chainInstrumentId || !chainMethodId || !chainMaterialId) {
      setValidationError(
        "Cần đủ danh mục Xét nghiệm, Thiết bị, Phương pháp và Vật liệu QC để tạo chuỗi mới.",
      );
      return;
    }

    createChainMutation.mutate({
      lab_id: labId,
      analyte_id: chainAnalyteId,
      instrument_id: chainInstrumentId,
      method_id: chainMethodId,
      qc_material_id: chainMaterialId,
      display_color: displayColor || undefined,
    });
  };

  const handleCreateLimit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setValidationError(null);
    setSuccessMsg(null);

    if (!selectedChain) {
      setValidationError("Vui lòng chọn một chuỗi QC trước khi thiết lập ngưỡng kiểm soát.");
      return;
    }
    if (!limitLotId) {
      setValidationError("Vui lòng chọn lô QC áp dụng ngưỡng kiểm soát.");
      return;
    }
    const parsedMean = Number(limitMean.replace(",", "."));
    const parsedSd = Number(limitSd.replace(",", "."));
    const parsedMfg = limitMfgMean.trim() ? Number(limitMfgMean.replace(",", ".")) : undefined;

    if (!Number.isFinite(parsedMean)) {
      setValidationError("Giá trị Mean không hợp lệ.");
      return;
    }
    if (!Number.isFinite(parsedSd) || parsedSd <= 0) {
      setValidationError("Độ lệch chuẩn SD phải là số dương (> 0).");
      return;
    }
    if (parsedMfg !== undefined && !Number.isFinite(parsedMfg)) {
      setValidationError("Mean nhà sản xuất không hợp lệ.");
      return;
    }

    createLimitMutation.mutate({
      chainId: selectedChain.id,
      body: {
        lot_id: limitLotId,
        level_no: limitLevel,
        mean: parsedMean,
        sd: parsedSd,
        mfg_mean: parsedMfg,
        effective_from: limitEffectiveFrom,
      },
    });
  };

  const chainLots = React.useMemo(() => {
    if (!selectedChain) return lots;
    const filtered = lots.filter((l) => l.qc_material_id === selectedChain.qc_material_id);
    return filtered.length > 0 ? filtered : lots;
  }, [lots, selectedChain]);

  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      title="Thiết lập nhanh danh mục IQC"
      description="Tạo nhanh Lô QC, Chuỗi QC hoặc Khoảng kiểm soát (Mean/SD) trực tiếp qua API Rust."
      className="w-[min(94vw,38rem)]"
    >
      <div className="space-y-4">
        {/* Mode switcher */}
        <div
          className="grid grid-cols-3 gap-1.5 rounded-lg bg-muted p-1"
          role="tablist"
          aria-label="Chọn loại thiết lập IQC"
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab === "lot"}
            onClick={() => {
              setTab("lot");
              setValidationError(null);
              setSuccessMsg(null);
            }}
            className={cn(
              "flex items-center justify-center gap-1.5 rounded-md px-2.5 py-2 text-xs font-medium transition-colors",
              tab === "lot"
                ? "bg-card text-foreground shadow-sm"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <PackagePlus className="size-3.5" aria-hidden="true" />
            <span>Lô QC mới</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "chain"}
            onClick={() => {
              setTab("chain");
              setValidationError(null);
              setSuccessMsg(null);
            }}
            className={cn(
              "flex items-center justify-center gap-1.5 rounded-md px-2.5 py-2 text-xs font-medium transition-colors",
              tab === "chain"
                ? "bg-card text-foreground shadow-sm"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <Layers className="size-3.5" aria-hidden="true" />
            <span>Chuỗi QC mới</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "limit"}
            onClick={() => {
              setTab("limit");
              setValidationError(null);
              setSuccessMsg(null);
            }}
            className={cn(
              "flex items-center justify-center gap-1.5 rounded-md px-2.5 py-2 text-xs font-medium transition-colors",
              tab === "limit"
                ? "bg-card text-foreground shadow-sm"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <Sliders className="size-3.5" aria-hidden="true" />
            <span>Ngưỡng Mean/SD</span>
          </button>
        </div>

        {activeError ? (
          <Alert variant="destructive">
            <AlertTriangle aria-hidden="true" />
            <AlertTitle>Không thể lưu</AlertTitle>
            <AlertDescription>{activeError}</AlertDescription>
          </Alert>
        ) : null}

        {successMsg ? (
          <Alert variant="success" role="status" aria-live="polite">
            <CheckCircle2 aria-hidden="true" />
            <AlertTitle>Thao tác thành công</AlertTitle>
            <AlertDescription>{successMsg}</AlertDescription>
          </Alert>
        ) : null}

        {tab === "lot" ? (
          <form onSubmit={handleCreateLot} className="space-y-4" aria-label="Tạo lô QC mới">
            <div className="space-y-1.5">
              <Label htmlFor="qc-lot-material">
                Vật liệu QC <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <select
                id="qc-lot-material"
                name="qc_material_id"
                required
                autoFocus
                className={SELECT_CLASS}
                value={lotMaterialId}
                onChange={(e) => setLotMaterialId(e.target.value)}
              >
                <option value="">-- Chọn vật liệu QC --</option>
                {materials.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name} {m.manufacturer ? `(${m.manufacturer})` : ""} • {m.levels_count} mức
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="qc-lot-code">
                Mã lô QC (ẩn danh) <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id="qc-lot-code"
                name="lot_code"
                required
                spellCheck={false}
                autoCapitalize="characters"
                enterKeyHint="next"
                placeholder="VD: QC-BIO-2611A"
                value={lotCode}
                onChange={(e) => setLotCode(e.target.value)}
              />
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="qc-lot-closed-expiry">
                  HSD đóng nắp (Closed) <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <Input
                  id="qc-lot-closed-expiry"
                  name="closed_expiry_date"
                  type="date"
                  required
                  value={closedExpiry}
                  onChange={(e) => setClosedExpiry(e.target.value)}
                />
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="qc-lot-open-expiry">HSD mở nắp (Open — tùy chọn)</Label>
                <Input
                  id="qc-lot-open-expiry"
                  name="open_expiry_date"
                  type="date"
                  value={openExpiry}
                  onChange={(e) => setOpenExpiry(e.target.value)}
                />
              </div>
            </div>

            <div className="flex items-center justify-end gap-2 border-t pt-4">
              <Button type="button" variant="outline" onClick={onClose}>
                Đóng
              </Button>
              <Button type="submit" disabled={createLotMutation.isPending}>
                {createLotMutation.isPending ? (
                  <>
                    <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                    <span>Đang tạo…</span>
                  </>
                ) : (
                  <span>Tạo lô QC</span>
                )}
              </Button>
            </div>
          </form>
        ) : null}

        {tab === "chain" ? (
          <form onSubmit={handleCreateChain} className="space-y-4" aria-label="Tạo chuỗi QC mới">
            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="qc-chain-analyte">
                  Xét nghiệm (Analyte) <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <select
                  id="qc-chain-analyte"
                  name="analyte_id"
                  required
                  autoFocus
                  className={SELECT_CLASS}
                  value={chainAnalyteId}
                  onChange={(e) => setChainAnalyteId(e.target.value)}
                >
                  <option value="">-- Chọn xét nghiệm --</option>
                  {analytes.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.code} — {a.name} {a.unit ? `(${a.unit})` : ""}
                    </option>
                  ))}
                </select>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="qc-chain-instrument">
                  Thiết bị <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <select
                  id="qc-chain-instrument"
                  name="instrument_id"
                  required
                  className={SELECT_CLASS}
                  value={chainInstrumentId}
                  onChange={(e) => setChainInstrumentId(e.target.value)}
                >
                  <option value="">-- Chọn thiết bị --</option>
                  {instruments.map((inst) => (
                    <option key={inst.id} value={inst.id}>
                      {inst.code} — {inst.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="qc-chain-method">
                  Phương pháp <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <select
                  id="qc-chain-method"
                  name="method_id"
                  required
                  className={SELECT_CLASS}
                  value={chainMethodId}
                  onChange={(e) => setChainMethodId(e.target.value)}
                >
                  <option value="">-- Chọn phương pháp --</option>
                  {methods.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name}
                    </option>
                  ))}
                </select>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="qc-chain-material">
                  Vật liệu QC <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <select
                  id="qc-chain-material"
                  name="qc_material_id"
                  required
                  className={SELECT_CLASS}
                  value={chainMaterialId}
                  onChange={(e) => setChainMaterialId(e.target.value)}
                >
                  <option value="">-- Chọn vật liệu QC --</option>
                  {materials.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="qc-chain-color">Màu nhận diện chuỗi</Label>
              <div className="flex items-center gap-3">
                <input
                  id="qc-chain-color"
                  name="display_color"
                  type="color"
                  value={displayColor}
                  onChange={(e) => setDisplayColor(e.target.value)}
                  className="h-9 w-12 cursor-pointer rounded-md border border-input bg-card p-1"
                />
                <span className="font-mono text-xs text-muted-foreground">{displayColor}</span>
              </div>
            </div>

            <div className="flex items-center justify-end gap-2 border-t pt-4">
              <Button type="button" variant="outline" onClick={onClose}>
                Đóng
              </Button>
              <Button type="submit" disabled={createChainMutation.isPending}>
                {createChainMutation.isPending ? (
                  <>
                    <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                    <span>Đang tạo…</span>
                  </>
                ) : (
                  <span>Tạo chuỗi QC</span>
                )}
              </Button>
            </div>
          </form>
        ) : null}

        {tab === "limit" ? (
          <form
            onSubmit={handleCreateLimit}
            className="space-y-4"
            aria-label="Thiết lập khoảng kiểm soát"
          >
            {!selectedChain ? (
              <Alert variant="warning">
                <AlertTriangle aria-hidden="true" />
                <AlertTitle>Chưa chọn chuỗi QC</AlertTitle>
                <AlertDescription>
                  Hãy chọn hoặc tạo một chuỗi QC trước khi thiết lập ngưỡng Mean / SD.
                </AlertDescription>
              </Alert>
            ) : null}

            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="qc-limit-lot">
                  Lô QC <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <select
                  id="qc-limit-lot"
                  name="lot_id"
                  required
                  autoFocus
                  className={SELECT_CLASS}
                  value={limitLotId}
                  onChange={(e) => setLimitLotId(e.target.value)}
                >
                  <option value="">-- Chọn lô QC --</option>
                  {chainLots.map((lot) => (
                    <option key={lot.id} value={lot.id}>
                      {lot.lot_code} (HSD {lot.open_expiry_date ?? lot.closed_expiry_date})
                    </option>
                  ))}
                </select>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="qc-limit-date">
                  Ngày hiệu lực <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <Input
                  id="qc-limit-date"
                  name="effective_from"
                  type="date"
                  required
                  value={limitEffectiveFrom}
                  onChange={(e) => setLimitEffectiveFrom(e.target.value)}
                />
              </div>
            </div>

            <fieldset className="space-y-1.5">
              <legend className="text-sm font-medium text-foreground">Mức QC</legend>
              <div className="flex flex-wrap gap-3">
                {[1, 2, 3].map((lvl) => (
                  <label
                    key={lvl}
                    className={cn(
                      "inline-flex cursor-pointer items-center gap-2 rounded-md border px-3 py-1.5 text-xs font-medium",
                      limitLevel === lvl
                        ? "border-primary bg-accent text-accent-foreground"
                        : "bg-background text-foreground",
                    )}
                  >
                    <input
                      type="radio"
                      name="limit_level_no"
                      value={lvl}
                      checked={limitLevel === lvl}
                      onChange={() => setLimitLevel(lvl)}
                      className="accent-primary"
                    />
                    <span>Mức {lvl}</span>
                  </label>
                ))}
              </div>
            </fieldset>

            <div className="grid gap-3 sm:grid-cols-3">
              <div className="space-y-1.5">
                <Label htmlFor="qc-limit-mean">
                  Mean Lab <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <Input
                  id="qc-limit-mean"
                  name="mean"
                  type="text"
                  inputMode="decimal"
                  required
                  placeholder="VD: 5.50"
                  value={limitMean}
                  onChange={(e) => setLimitMean(e.target.value)}
                />
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="qc-limit-sd">
                  SD (&gt; 0) <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <Input
                  id="qc-limit-sd"
                  name="sd"
                  type="text"
                  inputMode="decimal"
                  required
                  placeholder="VD: 0.11"
                  value={limitSd}
                  onChange={(e) => setLimitSd(e.target.value)}
                />
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="qc-limit-mfg">Mean NSX (tùy chọn)</Label>
                <Input
                  id="qc-limit-mfg"
                  name="mfg_mean"
                  type="text"
                  inputMode="decimal"
                  placeholder="VD: 5.45"
                  value={limitMfgMean}
                  onChange={(e) => setLimitMfgMean(e.target.value)}
                />
              </div>
            </div>

            <div className="flex items-center justify-end gap-2 border-t pt-4">
              <Button type="button" variant="outline" onClick={onClose}>
                Đóng
              </Button>
              <Button type="submit" disabled={createLimitMutation.isPending || !selectedChain}>
                {createLimitMutation.isPending ? (
                  <>
                    <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                    <span>Đang lưu…</span>
                  </>
                ) : (
                  <span>Lưu ngưỡng hiệu lực</span>
                )}
              </Button>
            </div>
          </form>
        ) : null}
      </div>
    </ModalDialog>
  );
}
