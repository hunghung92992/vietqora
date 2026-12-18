import { Download, Loader2, Plus, RefreshCw, UserCheck } from "lucide-react";
import { Link } from "react-router-dom";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Select } from "@/components/ui/select";
import type { EqaAssigneeOption, EqaPermissions, EqaProgram, EqaRound } from "../types";
import { AssigneeCell, eqaErrorText, formatAssigneeLabel } from "./assigneeUi";

export const ASSIGNEE_FILTER_ME = "__ME__";
export const ASSIGNEE_FILTER_UNASSIGNED = "__UNASSIGNED__";

function phaseLabel(phase: EqaRound["phase"]): string {
  if (phase === "PHASE_A_SUBMIT") return "Giai đoạn A · Nộp kết quả";
  if (phase === "PHASE_B_EVAL") return "Giai đoạn B · Đánh giá";
  if (phase === "LOCKED") return "Đã khóa";
  return "Đã hủy";
}

function daysUntil(date: string): number {
  const today = new Date();
  const due = new Date(`${date}T00:00:00`);
  const start = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  return Math.ceil((due.getTime() - start.getTime()) / 86_400_000);
}

function DueBadge({ date, phase }: { date: string; phase: EqaRound["phase"] }) {
  if (phase === "VOID") return <Badge variant="destructive">Đã hủy · Không tính thống kê</Badge>;
  if (phase === "LOCKED") return <span className="text-xs text-muted-foreground">Hạn {date}</span>;
  const days = daysUntil(date);
  if (days < 0) return <Badge variant="destructive">Quá hạn {Math.abs(days)} ngày</Badge>;
  if (days === 0) return <Badge variant="destructive">Hạn hôm nay</Badge>;
  if (days <= 1) return <Badge variant="destructive">Còn {days} ngày</Badge>;
  if (days <= 5) return <Badge variant="warning">Còn {days} ngày</Badge>;
  return <span className="text-xs text-muted-foreground">Hạn {date}</span>;
}

export function RoundsCard({
  rounds,
  programs,
  assignees,
  loading,
  error,
  permissions,
  currentUserId,
  year,
  exporting,
  programId,
  assigneeFilter,
  includeVoid,
  onProgramChange,
  onAssigneeFilterChange,
  onIncludeVoidChange,
  onExport,
  onCreate,
  onAssign,
}: {
  rounds: EqaRound[];
  programs: EqaProgram[];
  assignees: EqaAssigneeOption[];
  loading: boolean;
  error: unknown;
  permissions: EqaPermissions;
  currentUserId: string | undefined;
  year: number;
  exporting: boolean;
  programId: string;
  assigneeFilter: string;
  includeVoid: boolean;
  onProgramChange: (value: string) => void;
  onAssigneeFilterChange: (value: string) => void;
  onIncludeVoidChange: (checked: boolean) => void;
  onExport: () => void;
  onCreate: () => void;
  onAssign: (round: EqaRound) => void;
}) {
  return (
    <Card className="min-w-0">
      <CardHeader className="flex-row flex-wrap items-center justify-between gap-2 space-y-0">
        <CardTitle>Đợt mẫu EQA</CardTitle>
        <div className="flex flex-wrap gap-2">
          {!permissions.isViewer ? (
            <Button variant="outline" size="sm" disabled={exporting} onClick={onExport}>
              <Download aria-hidden="true" /> {exporting ? "Đang tải…" : `Kế hoạch ${year}`}
            </Button>
          ) : null}
          {permissions.canManagePrograms ? (
            <Button size="sm" onClick={onCreate}>
              <Plus aria-hidden="true" /> Tạo đợt
            </Button>
          ) : null}
        </div>
      </CardHeader>
      <CardContent className="min-w-0 space-y-3">
        <div className="grid min-w-0 gap-2 sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto]">
          <Select
            aria-label="Lọc theo chương trình"
            value={programId}
            onChange={(event) => onProgramChange(event.target.value)}
          >
            <option value="">Tất cả chương trình</option>
            {programs.map((item) => (
              <option key={item.id} value={item.id}>
                {item.program_name}
              </option>
            ))}
          </Select>
          <Select
            aria-label="Lọc theo người thực hiện"
            value={assigneeFilter}
            onChange={(event) => onAssigneeFilterChange(event.target.value)}
          >
            <option value="">Tất cả người thực hiện</option>
            {!permissions.isViewer ? (
              <option value={ASSIGNEE_FILTER_ME}>Đợt tôi phụ trách</option>
            ) : null}
            <option value={ASSIGNEE_FILTER_UNASSIGNED}>Chưa phân công</option>
            {assignees.map((person) => (
              <option key={person.id} value={person.id}>
                {formatAssigneeLabel(person.full_name, person.employee_code, permissions.canAssign)}
              </option>
            ))}
          </Select>
          <label className="flex items-center gap-2 rounded-md border px-3 py-1.5 text-xs">
            <input
              type="checkbox"
              checked={includeVoid}
              onChange={(event) => onIncludeVoidChange(event.target.checked)}
            />
            <span>Hiện đợt đã hủy</span>
          </label>
        </div>
        {error ? (
          <Alert variant="destructive" role="alert">
            <AlertDescription>{eqaErrorText(error)}</AlertDescription>
          </Alert>
        ) : null}
        <div
          className="relative max-w-full overflow-x-auto rounded-md border"
          tabIndex={0}
          role="region"
          aria-label="Danh sách đợt mẫu EQA"
        >
          <table className="w-full min-w-[820px] text-sm" aria-busy={loading}>
            <caption className="sr-only">Danh sách đợt mẫu ngoại kiểm EQA</caption>
            <thead className="bg-muted/50 text-left">
              <tr>
                <th scope="col" className="px-3 py-2">Đợt mẫu</th>
                <th scope="col" className="px-3 py-2">Chương trình</th>
                <th scope="col" className="px-3 py-2">Người thực hiện</th>
                <th scope="col" className="px-3 py-2">Hạn báo cáo</th>
                <th scope="col" className="px-3 py-2">KQ</th>
                <th scope="col" className="relative px-3 py-2">
                  <span className="sr-only">Thao tác</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {loading ? (
                <tr>
                  <td colSpan={6} className="px-3 py-8 text-center text-muted-foreground">
                    <span className="inline-flex items-center gap-2" role="status">
                      <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                      Đang tải đợt mẫu…
                    </span>
                  </td>
                </tr>
              ) : rounds.length === 0 ? (
                <tr>
                  <td colSpan={6} className="px-3 py-8 text-center text-muted-foreground">
                    Chưa có đợt mẫu phù hợp.
                  </td>
                </tr>
              ) : (
                rounds.map((item) => {
                  const canAssignRound =
                    permissions.canAssign &&
                    (item.phase === "PHASE_A_SUBMIT" || item.phase === "PHASE_B_EVAL");
                  return (
                    <tr key={item.id} className="border-t">
                      <td className="px-3 py-2">
                        <Link
                          className="font-medium text-primary hover:underline"
                          to={`?tab=results&round=${item.id}`}
                        >
                          {item.round_code}
                        </Link>
                        <p className="text-xs text-muted-foreground">{phaseLabel(item.phase)}</p>
                      </td>
                      <td className="px-3 py-2">{item.program_name}</td>
                      <td className="px-3 py-2">
                        <AssigneeCell
                          assignedTo={item.assigned_to}
                          name={item.assigned_to_name}
                          code={item.assigned_to_code}
                          currentUserId={currentUserId}
                          showCode={permissions.canAssign}
                        />
                      </td>
                      <td className="px-3 py-2">
                        <DueBadge date={item.due_date} phase={item.phase} />
                      </td>
                      <td className="px-3 py-2 tabular-nums">
                        {item.sample_count} mẫu · {item.fail_count} lỗi
                      </td>
                      <td className="px-3 py-2 text-right">
                        <div className="inline-flex items-center justify-end gap-1.5">
                          {canAssignRound ? (
                            <Button
                              variant="outline"
                              size="sm"
                              aria-label={`Phân công đợt ${item.round_code} (${item.program_name})`}
                              onClick={() => onAssign(item)}
                            >
                              <UserCheck aria-hidden="true" /> Phân công
                            </Button>
                          ) : null}
                          <Button asChild variant="outline" size="sm">
                            <Link to={`?tab=results&round=${item.id}`}>
                              <RefreshCw aria-hidden="true" /> Kết quả
                            </Link>
                          </Button>
                        </div>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}
