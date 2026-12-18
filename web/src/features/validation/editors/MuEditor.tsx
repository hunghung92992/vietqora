import * as React from "react";
import { DatabaseZap } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { MuPullResponse } from "../types";
import type { EditorProps } from "./Ep15Editor";
import { MuPullSourcesPanel } from "./MuPullSourcesPanel";

export interface MuEditorProps extends EditorProps {
  muPullData?: MuPullResponse | null;
  muPullBusy?: boolean;
  onPullMu?: (opts: {
    from_date?: string;
    to_date?: string;
    unit_mode: "ABSOLUTE" | "PERCENT";
  }) => void;
}

function toOptNum(raw: string): number | undefined {
  if (!raw.trim()) return undefined;
  const n = Number(raw);
  return Number.isFinite(n) ? n : undefined;
}

export function MuEditor({
  value,
  disabled,
  onChange,
  muPullData,
  muPullBusy,
  onPullMu,
}: MuEditorProps) {
  const [fromDate, setFromDate] = React.useState("");
  const [toDate, setToDate] = React.useState("");

  const unitMode = value.unit_mode === "PERCENT" ? "PERCENT" : "ABSOLUTE";
  const uRw = typeof value.u_rw === "number" ? value.u_rw : "";
  const uCal = typeof value.u_cal === "number" ? value.u_cal : "";
  const expandedUCal = typeof value.expanded_u_cal === "number" ? value.expanded_u_cal : "";
  const kCal = typeof value.k_cal === "number" ? value.k_cal : 2;
  const uBias = typeof value.u_bias === "number" ? value.u_bias : 0;
  const kCov = typeof value.k_cov === "number" ? value.k_cov : 2;
  const concentration = typeof value.concentration === "number" ? value.concentration : "";
  const uMax = typeof value.u_max === "number" ? value.u_max : "";
  const iqcNPoints = typeof value.iqc_n_points === "number" ? value.iqc_n_points : "";

  const patch = (updates: Record<string, unknown>) => {
    onChange({
      unit_mode: unitMode,
      u_bias: typeof value.u_bias === "number" ? value.u_bias : 0,
      k_cov: typeof value.k_cov === "number" ? value.k_cov : 2,
      ...value,
      ...updates,
    });
  };

  return (
    <div className="space-y-4">
      {!disabled && onPullMu ? (
        <div className="space-y-3 rounded-md border border-primary/20 bg-accent/40 p-3 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <p className="font-semibold text-foreground">
                Kéo tự động nguồn dữ liệu sống (chỉ đọc Nội kiểm &amp; Ngoại kiểm)
              </p>
              <p className="text-muted-foreground">
                Gộp bậc tự do u_Rw từ các lô Nội kiểm IQC và tính u_bias từ Ngoại kiểm EQA (loại bỏ hoàn toàn đợt VOID).
              </p>
            </div>
            <Button
              type="button"
              size="sm"
              disabled={muPullBusy}
              onClick={() =>
                onPullMu({
                  from_date: fromDate || undefined,
                  to_date: toDate || undefined,
                  unit_mode: unitMode,
                })
              }
            >
              <DatabaseZap className="size-3.5" aria-hidden="true" />
              <span>{muPullBusy ? "Đang kéo…" : "Kéo u_Rw (IQC) & u_bias (EQA)"}</span>
            </Button>
          </div>
          <div className="grid gap-2.5 sm:grid-cols-2 lg:max-w-md">
            <label className="space-y-1 font-medium text-foreground">
              <span>Từ ngày (mặc định 180 ngày)</span>
              <Input
                type="date"
                aria-label="Ngày bắt đầu kéo dữ liệu MU"
                value={fromDate}
                onChange={(e) => setFromDate(e.target.value)}
                className="h-8 bg-card text-xs tabular-nums"
              />
            </label>
            <label className="space-y-1 font-medium text-foreground">
              <span>Đến ngày (mặc định hôm nay)</span>
              <Input
                type="date"
                aria-label="Ngày kết thúc kéo dữ liệu MU"
                value={toDate}
                onChange={(e) => setToDate(e.target.value)}
                className="h-8 bg-card text-xs tabular-nums"
              />
            </label>
          </div>
        </div>
      ) : null}

      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <label className="space-y-1 text-xs font-medium">
          <span>Chế độ đơn vị tính MU</span>
          <Select
            disabled={disabled}
            value={unitMode}
            onChange={(e) =>
              patch({ unit_mode: e.target.value === "PERCENT" ? "PERCENT" : "ABSOLUTE" })
            }
          >
            <option value="ABSOLUTE">Tuyệt đối (SD / đơn vị đo)</option>
            <option value="PERCENT">Tương đối (CV% / %)</option>
          </Select>
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>u_Rw — Tái lặp dài hạn IQC (*)</span>
          <Input type="number" step="any" disabled={disabled} value={uRw} onChange={(e) => patch({ u_rw: toOptNum(e.target.value) })} />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>Số điểm IQC nguồn</span>
          <Input
            type="number"
            step="1"
            disabled={disabled}
            value={iqcNPoints}
            onChange={(e) => {
              const n = toOptNum(e.target.value);
              patch({ iqc_n_points: n !== undefined ? Math.max(0, Math.round(n)) : undefined });
            }}
          />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>U_cal mở rộng (từ COA chuẩn)</span>
          <Input
            type="number"
            step="any"
            disabled={disabled}
            value={expandedUCal}
            onChange={(e) => patch({ expanded_u_cal: toOptNum(e.target.value), u_cal: undefined })}
          />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>Hệ số phủ k_cal</span>
          <Input type="number" step="any" disabled={disabled} value={kCal} onChange={(e) => patch({ k_cal: toOptNum(e.target.value) ?? 2 })} />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>Hoặc u_cal chuẩn trực tiếp</span>
          <Input type="number" step="any" disabled={disabled} value={uCal} onChange={(e) => patch({ u_cal: toOptNum(e.target.value) })} />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>u_bias — Thành phần độ chệch EQA</span>
          <Input type="number" step="any" disabled={disabled} value={uBias} onChange={(e) => patch({ u_bias: toOptNum(e.target.value) ?? 0 })} />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>Hệ số phủ mở rộng k (thường k = 2)</span>
          <Input type="number" step="any" disabled={disabled} value={kCov} onChange={(e) => patch({ k_cov: toOptNum(e.target.value) ?? 2 })} />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>Mức nồng độ đánh giá (tính U%)</span>
          <Input type="number" step="any" disabled={disabled} value={concentration} onChange={(e) => patch({ concentration: toOptNum(e.target.value) })} />
        </label>

        <label className="space-y-1 text-xs font-medium">
          <span>Giới hạn mục tiêu u_max (tùy chọn)</span>
          <Input type="number" step="any" disabled={disabled} value={uMax} onChange={(e) => patch({ u_max: toOptNum(e.target.value) })} />
        </label>
      </div>

      {muPullData ? <MuPullSourcesPanel data={muPullData} /> : null}
    </div>
  );
}
