import * as React from "react";
import { ShieldAlert, UserPlus } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { PERSONNEL_DOSSIER_KINDS, formatPct } from "./constants";
import type { PersonnelMatrixResponse } from "./types";

interface PersonnelMatrixPanelProps {
  canView: boolean;
  canManage: boolean;
  data: PersonnelMatrixResponse | undefined;
  isLoading: boolean;
  busy: boolean;
  onCreatePersonnel: (body: {
    full_name_display: string;
    joined_date: string;
    position_title: string;
    department: string;
  }) => void;
}

function cellLabel(status: string): { text: string; cls: string } {
  switch (status) {
    case "VERIFIED":
      return { text: "Đạt", cls: "bg-green-50 text-green-700 border-green-200" };
    case "SUBMITTED":
      return { text: "Chờ duyệt", cls: "bg-amber-50 text-amber-800 border-amber-200" };
    case "EXPIRED":
      return { text: "Hết hạn", cls: "bg-red-50 text-red-700 border-red-200" };
    default:
      return { text: "Thiếu", cls: "bg-muted/50 text-muted-foreground border-border" };
  }
}

export function PersonnelMatrixPanel({
  canView,
  canManage,
  data,
  isLoading,
  busy,
  onCreatePersonnel,
}: PersonnelMatrixPanelProps) {
  const [showAdd, setShowAdd] = React.useState(false);
  const [name, setName] = React.useState("");
  const [pos, setPos] = React.useState("");
  const [dep, setDep] = React.useState("");
  const [joined, setJoined] = React.useState("2026-01-01");

  if (!canView) {
    return (
      <div className="flex items-start gap-2 rounded-md border border-border bg-muted/30 p-4 text-xs text-muted-foreground">
        <ShieldAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
        <span>
          Hồ sơ nhân sự chi tiết được bảo vệ theo phân quyền Chương III. Tài khoản chỉ xem sử dụng chỉ số tổng hợp tại tab Liên kết sống.
        </span>
      </div>
    );
  }

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !pos.trim() || !dep.trim()) return;
    onCreatePersonnel({
      full_name_display: name.trim(),
      joined_date: joined,
      position_title: pos.trim(),
      department: dep.trim(),
    });
    setName("");
    setPos("");
    setDep("");
    setShowAdd(false);
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs">
          <span className="font-medium text-foreground">Ma trận hồ sơ nhân sự (12 mục bắt buộc)</span>
          {data && (
            <Badge variant="secondary">
              Hoàn thành {data.verified_count}/{data.total_required} ({formatPct(data.completion_pct)})
            </Badge>
          )}
        </div>
        {canManage && (
          <Button type="button" size="sm" onClick={() => setShowAdd((v) => !v)}>
            <UserPlus className="mr-1 size-3.5" aria-hidden="true" />
            Thêm nhân sự
          </Button>
        )}
      </div>

      {showAdd && canManage && (
        <form
          onSubmit={handleSubmit}
          className="grid grid-cols-1 gap-2 rounded-md border border-border bg-muted/20 p-3 sm:grid-cols-5"
        >
          <input
            type="text"
            required
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Họ tên hiển thị..."
            className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
          />
          <input
            type="text"
            required
            value={pos}
            onChange={(e) => setPos(e.target.value)}
            placeholder="Chức danh..."
            className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
          />
          <input
            type="text"
            required
            value={dep}
            onChange={(e) => setDep(e.target.value)}
            placeholder="Bộ phận..."
            className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
          />
          <input
            type="date"
            required
            value={joined}
            onChange={(e) => setJoined(e.target.value)}
            aria-label="Ngày vào làm"
            className="h-8 rounded-md border border-input bg-background px-2 text-xs"
          />
          <Button type="submit" size="sm" disabled={busy}>
            Lưu nhân sự
          </Button>
        </form>
      )}

      {isLoading ? (
        <p className="text-xs text-muted-foreground">Đang tải ma trận nhân sự…</p>
      ) : !data || data.personnel.length === 0 ? (
        <p className="rounded-md border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
          Chưa có hồ sơ nhân sự nào trong phòng xét nghiệm.
        </p>
      ) : (
        <div className="overflow-x-auto rounded-md border border-border">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-border bg-muted/30 text-muted-foreground">
              <tr>
                <th scope="col" className="sticky left-0 bg-muted/30 px-2.5 py-2 font-medium">Nhân sự</th>
                {PERSONNEL_DOSSIER_KINDS.map((k) => (
                  <th key={k.kind} scope="col" className="whitespace-nowrap px-2 py-2 text-center font-medium">
                    {k.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-border/60">
              {data.personnel.map((row) => (
                <tr key={row.id}>
                  <td className="sticky left-0 bg-card px-2.5 py-2">
                    <div className="font-medium text-foreground">{row.full_name_display}</div>
                    <div className="text-[11px] text-muted-foreground">
                      {row.position_title} · {row.department}
                    </div>
                  </td>
                  {PERSONNEL_DOSSIER_KINDS.map((k) => {
                    const cell = cellLabel(row.records[k.kind] ?? "MISSING");
                    return (
                      <td key={k.kind} className="px-1.5 py-2 text-center">
                        <span className={`inline-block rounded border px-1.5 py-0.5 text-[11px] ${cell.cls}`}>
                          {cell.text}
                        </span>
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
