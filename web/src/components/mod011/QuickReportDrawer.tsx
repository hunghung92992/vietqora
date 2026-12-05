import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ShieldAlert } from "lucide-react";

import {
  CAPA_RISK_META,
  CAPA_SOURCE_LABELS,
  CAPA_SUB_SOURCE_LABELS,
} from "@/components/mod011/constants";
import { LAB_DEPARTMENTS } from "@/components/mod014/constants";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import type {
  CapaIncidentDetailDto,
  CapaRiskLevel,
  CapaSourceType,
  CapaSubSource,
  CreateCapaIncidentRequest,
} from "@/lib/types";

interface QuickReportDrawerProps {
  open: boolean;
  onClose: () => void;
  onCreated: (created: CapaIncidentDetailDto) => void;
}

export function QuickReportDrawer({
  open,
  onClose,
  onCreated,
}: QuickReportDrawerProps) {
  const queryClient = useQueryClient();
  const { me } = useAuth();
  const hasMod014 = Boolean(me?.tenant.enabled_modules.includes("MOD-014"));

  const [title, setTitle] = React.useState("");
  const [sourceType, setSourceType] = React.useState<CapaSourceType>("ANALYTICAL");
  const [subSource, setSubSource] = React.useState<CapaSubSource | "">("PRE_ANALYTICAL");
  const [riskLevel, setRiskLevel] = React.useState<CapaRiskLevel>("MEDIUM");
  const [department, setDepartment] = React.useState("GENERAL");
  const [equipmentId, setEquipmentId] = React.useState("");
  const [inventoryLotId, setInventoryLotId] = React.useState("");
  const [dueDate, setDueDate] = React.useState("");
  const [description, setDescription] = React.useState("");
  const [immediateAction, setImmediateAction] = React.useState("");
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    prevOpenRef.current = open;
    if (!justOpened) return;
    setTitle("");
    setSourceType("ANALYTICAL");
    setSubSource("PRE_ANALYTICAL");
    setRiskLevel("MEDIUM");
    setDepartment("GENERAL");
    setEquipmentId("");
    setInventoryLotId("");
    setDueDate("");
    setDescription("");
    setImmediateAction("");
    setErrorMsg(null);
  }, [open]);

  const equipmentQuery = useQuery({
    queryKey: ["mod011", "equipment-select"],
    queryFn: () => apiClient.listEquipment({}),
    enabled: open && hasMod014,
  });

  const lotsQuery = useQuery({
    queryKey: ["mod011", "inventory-lots-select"],
    queryFn: () => apiClient.listInventoryLots({}),
    enabled: open && hasMod014 && sourceType === "INVENTORY",
  });

  const createMutation = useMutation({
    mutationFn: async () => {
      const trimmedTitle = title.trim();
      const trimmedDesc = description.trim();
      if (!trimmedTitle) throw new Error("Vui lòng nhập tiêu đề sự cố / SKPH.");
      if (!trimmedDesc) throw new Error("Vui lòng mô tả diễn biến sự cố.");

      const payload: CreateCapaIncidentRequest = {
        title: trimmedTitle,
        source_type: sourceType,
        sub_source:
          sourceType === "ANALYTICAL" && subSource
            ? (subSource as CapaSubSource)
            : null,
        department: department || null,
        risk_level: riskLevel,
        description: trimmedDesc,
        immediate_action: immediateAction.trim() || null,
        equipment_id: equipmentId || null,
        inventory_lot_id:
          sourceType === "INVENTORY" && inventoryLotId ? inventoryLotId : null,
        due_date: dueDate.trim() || null,
      };
      return apiClient.createCapaIncident(payload);
    },
    onSuccess: (created) => {
      void queryClient.invalidateQueries({ queryKey: ["mod011"] });
      void queryClient.invalidateQueries({ queryKey: ["dashboard"] });
      onCreated(created);
      onClose();
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể gửi phiếu sự cố. Vui lòng thử lại.");
    },
  });

  const equipmentList = equipmentQuery.data?.items ?? [];
  const lotList = lotsQuery.data ?? [];

  return (
    <RightDrawer
      open={open}
      preventClose={createMutation.isPending}
      onClose={() => {
        if (!createMutation.isPending) onClose();
      }}
      size="sm"
      title="Báo Sự cố / SKPH nhanh"
      description="Ghi nhận nhanh sự cố phát sinh trong ca trực để QA phân tích nguyên nhân và xử lý."
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={createMutation.isPending}
            onClick={onClose}
          >
            Hủy
          </Button>
          <Button
            type="submit"
            form="capa-quick-report-form"
            size="sm"
            disabled={createMutation.isPending}
          >
            {createMutation.isPending ? "Đang gửi…" : "Gửi phiếu sự cố"}
          </Button>
        </div>
      }
    >
      <form
        id="capa-quick-report-form"
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (createMutation.isPending) return;
          setErrorMsg(null);
          createMutation.mutate();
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
          <Label htmlFor="capa-q-title">Tiêu đề sự cố *</Label>
          <Input
            id="capa-q-title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="VD: Vỡ ống mẫu khi ly tâm, Máy báo lỗi kim hút…"
            maxLength={200}
            required
          />
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="capa-q-source">Nguồn phát sinh *</Label>
            <Select
              id="capa-q-source"
              value={sourceType}
              onChange={(e) => {
                const next = e.target.value as CapaSourceType;
                setSourceType(next);
                if (next !== "ANALYTICAL") setSubSource("");
                else if (!subSource) setSubSource("PRE_ANALYTICAL");
              }}
            >
              {(Object.keys(CAPA_SOURCE_LABELS) as CapaSourceType[]).map((src) => (
                <option key={src} value={src}>
                  {CAPA_SOURCE_LABELS[src]}
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="capa-q-risk">Mức độ nghiêm trọng *</Label>
            <Select
              id="capa-q-risk"
              value={riskLevel}
              onChange={(e) => setRiskLevel(e.target.value as CapaRiskLevel)}
            >
              {(Object.keys(CAPA_RISK_META) as CapaRiskLevel[]).map((rk) => (
                <option key={rk} value={rk}>
                  {CAPA_RISK_META[rk].label}
                </option>
              ))}
            </Select>
          </div>
        </div>

        {sourceType === "ANALYTICAL" && (
          <div className="space-y-1.5">
            <Label htmlFor="capa-q-sub">Giai đoạn xét nghiệm</Label>
            <Select
              id="capa-q-sub"
              value={subSource}
              onChange={(e) => setSubSource(e.target.value as CapaSubSource | "")}
            >
              <option value="">— Không phân tách —</option>
              {(Object.keys(CAPA_SUB_SOURCE_LABELS) as CapaSubSource[]).map((sub) => (
                <option key={sub} value={sub}>
                  {CAPA_SUB_SOURCE_LABELS[sub]}
                </option>
              ))}
            </Select>
          </div>
        )}

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="capa-q-dept">Bộ phận</Label>
            <Select
              id="capa-q-dept"
              value={department}
              onChange={(e) => setDepartment(e.target.value)}
            >
              {LAB_DEPARTMENTS.map((d) => (
                <option key={d.code} value={d.code}>
                  {d.label}
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="capa-q-due">Hạn xử lý dự kiến</Label>
            <Input
              id="capa-q-due"
              type="date"
              value={dueDate}
              onChange={(e) => setDueDate(e.target.value)}
              className="tabular-nums"
            />
          </div>
        </div>

        {hasMod014 && (
          <div className="space-y-1.5">
            <Label htmlFor="capa-q-eq">Thiết bị liên quan (tùy chọn)</Label>
            <Select
              id="capa-q-eq"
              value={equipmentId}
              onChange={(e) => setEquipmentId(e.target.value)}
            >
              <option value="">— Không gắn thiết bị —</option>
              {equipmentList.map((eq) => (
                <option key={eq.id} value={eq.id}>
                  {eq.code} — {eq.name}
                </option>
              ))}
            </Select>
          </div>
        )}

        {hasMod014 && sourceType === "INVENTORY" && (
          <div className="space-y-1.5">
            <Label htmlFor="capa-q-lot">Lô hóa chất / vật tư liên quan (tùy chọn)</Label>
            <Select
              id="capa-q-lot"
              value={inventoryLotId}
              onChange={(e) => setInventoryLotId(e.target.value)}
            >
              <option value="">— Không gắn lô kho —</option>
              {lotList.map((lot) => (
                <option key={lot.id} value={lot.id}>
                  [{lot.sku_code}] {lot.item_name} · Lô {lot.lot_number}
                </option>
              ))}
            </Select>
          </div>
        )}

        <div className="space-y-1.5">
          <Label htmlFor="capa-q-desc">Mô tả sự việc *</Label>
          <textarea
            id="capa-q-desc"
            rows={4}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Mô tả ngắn gọn hiện tượng, thời điểm phát hiện và ảnh hưởng chuyên môn…"
            maxLength={4000}
            required
            className="w-full rounded-md border border-input bg-card px-3 py-2 text-sm text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <p className="flex items-center gap-1.5 text-[11px] text-amber-800">
            <ShieldAlert className="size-3.5 shrink-0" aria-hidden="true" />
            <span>
              Không nhập họ tên, số điện thoại hoặc số CCCD của bệnh nhân.
            </span>
          </p>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="capa-q-imm">Hành động xử lý tức thời</Label>
          <textarea
            id="capa-q-imm"
            rows={3}
            value={immediateAction}
            onChange={(e) => setImmediateAction(e.target.value)}
            placeholder="VD: Dừng chạy mẫu trên máy, cách ly lô hóa chất, thông báo Trưởng ca…"
            maxLength={4000}
            className="w-full rounded-md border border-input bg-card px-3 py-2 text-sm text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
        </div>
      </form>
    </RightDrawer>
  );
}
