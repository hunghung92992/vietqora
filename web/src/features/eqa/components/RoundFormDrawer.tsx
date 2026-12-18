import * as React from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import type {
  CreateRoundRequest,
  EqaAssigneeOption,
  EqaProgram,
} from "../types";
import { AssigneeOptions, eqaErrorText } from "./assigneeUi";

export function RoundFormDrawer({
  open,
  programs,
  assignees,
  assigneesLoading = false,
  saving,
  error,
  onClose,
  onSubmit,
}: {
  open: boolean;
  programs: EqaProgram[];
  assignees: EqaAssigneeOption[];
  assigneesLoading?: boolean;
  saving: boolean;
  error: unknown;
  onClose: () => void;
  onSubmit: (body: CreateRoundRequest) => void;
}) {
  const [selectedProgramId, setSelectedProgramId] = React.useState(programs[0]?.id ?? "");
  const [assignedTo, setAssignedTo] = React.useState("");
  const hasAutoSelectedRef = React.useRef(Boolean(programs[0]?.id));

  React.useEffect(() => {
    if (!open || programs.length === 0) return;
    if (!hasAutoSelectedRef.current && !selectedProgramId) {
      hasAutoSelectedRef.current = true;
      setSelectedProgramId(programs[0].id);
    } else if (selectedProgramId && !programs.some((item) => item.id === selectedProgramId)) {
      setSelectedProgramId(programs[0].id);
    }
  }, [open, selectedProgramId, programs]);

  const handleClose = () => {
    if (saving) return;
    onClose();
  };

  const handleSubmit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const read = (name: string) =>
      (form.elements.namedItem(name) as HTMLInputElement | HTMLSelectElement | null)?.value.trim() ??
      "";
    onSubmit({
      program_id: selectedProgramId,
      round_code: read("round_code"),
      due_date: read("due_date"),
      received_date: read("received_date") || undefined,
      analyzed_date: read("analyzed_date") || undefined,
      report_received_date: read("report_received_date") || undefined,
      assigned_to: assignedTo || undefined,
    });
  };

  return (
    <RightDrawer
      open={open}
      onClose={handleClose}
      title="Tạo đợt mẫu EQA"
      description="Đợt mới bắt đầu ở giai đoạn tiếp nhận mẫu; có thể phân công người thực hiện ngay."
      preventClose={saving}
      footer={
        <>
          <Button variant="outline" type="button" disabled={saving} onClick={handleClose}>
            Hủy
          </Button>
          <Button type="submit" form="eqa-round-create-form" disabled={saving}>
            {saving ? "Đang tạo…" : "Tạo đợt mẫu"}
          </Button>
        </>
      }
    >
      <form id="eqa-round-create-form" className="space-y-3" onSubmit={handleSubmit}>
        <fieldset className="space-y-3">
          <legend className="text-sm font-semibold">Thông tin đợt mẫu</legend>
          <div className="space-y-1">
            <label className="block text-xs font-medium" htmlFor="eqa-round-program">
              Chương trình
            </label>
            <Select
              id="eqa-round-program"
              name="program_id"
              required
              value={selectedProgramId}
              onChange={(event) => setSelectedProgramId(event.target.value)}
            >
              <option value="">Chọn chương trình</option>
              {programs.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.program_name}
                </option>
              ))}
            </Select>
          </div>
          <div className="space-y-1">
            <label className="block text-xs font-medium" htmlFor="eqa-round-code">
              Mã đợt
            </label>
            <Input id="eqa-round-code" name="round_code" required placeholder="EQA-2026-R01" />
          </div>
          <div className="space-y-1">
            <label className="block text-xs font-medium" htmlFor="eqa-round-assigned-to">
              Người thực hiện (tùy chọn)
            </label>
            <Select
              id="eqa-round-assigned-to"
              name="assigned_to"
              aria-describedby="eqa-round-assigned-hint"
              value={assignedTo}
              onChange={(event) => setAssignedTo(event.target.value)}
            >
              <AssigneeOptions assignees={assignees} loading={assigneesLoading} />
            </Select>
            <p id="eqa-round-assigned-hint" className="text-xs text-muted-foreground">
              Một kỹ thuật viên có thể phụ trách đồng thời nhiều chương trình trong cùng một đợt mẫu.
            </p>
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-round-due">
                Hạn báo cáo
              </label>
              <Input id="eqa-round-due" name="due_date" required type="date" />
            </div>
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-round-received">
                Nhận mẫu
              </label>
              <Input id="eqa-round-received" name="received_date" type="date" />
            </div>
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-round-analyzed">
                Phân tích
              </label>
              <Input id="eqa-round-analyzed" name="analyzed_date" type="date" />
            </div>
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-round-report">
                Nhận báo cáo
              </label>
              <Input id="eqa-round-report" name="report_received_date" type="date" />
            </div>
          </div>
        </fieldset>
        {error ? (
          <Alert variant="destructive" role="alert">
            <AlertDescription>{eqaErrorText(error)}</AlertDescription>
          </Alert>
        ) : null}
      </form>
    </RightDrawer>
  );
}
