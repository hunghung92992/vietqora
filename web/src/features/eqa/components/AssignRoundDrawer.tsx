import * as React from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import type { EqaAssigneeOption, EqaRound } from "../types";
import { AssigneeOptions, eqaErrorText } from "./assigneeUi";

function formatAssignedTime(value: string | null): string | null {
  if (!value) return null;
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) return null;
  return new Intl.DateTimeFormat("vi-VN", {
    dateStyle: "short",
    timeStyle: "short",
  }).format(parsed);
}

export function AssignRoundDrawer({
  open,
  round,
  assignees,
  assigneesLoading = false,
  assigneesError = false,
  saving,
  error,
  onClose,
  onSubmit,
}: {
  open: boolean;
  round: EqaRound;
  assignees: EqaAssigneeOption[];
  assigneesLoading?: boolean;
  assigneesError?: boolean;
  saving: boolean;
  error: unknown;
  onClose: () => void;
  onSubmit: (roundId: string, assignedTo: string | null) => void;
}) {
  const [assignedTo, setAssignedTo] = React.useState(round.assigned_to ?? "");
  const assignedTime = formatAssignedTime(round.assigned_at);
  const unchanged = (assignedTo || null) === round.assigned_to;

  const handleClose = () => {
    if (saving) return;
    onClose();
  };

  const handleSubmit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (saving || unchanged) return;
    onSubmit(round.id, assignedTo || null);
  };

  return (
    <RightDrawer
      open={open}
      onClose={handleClose}
      title={`Phân công đợt ${round.round_code}`}
      description="Chỉ định hoặc thay đổi người thực hiện chính cho cặp Đợt × Chương trình EQA."
      preventClose={saving}
      footer={
        <>
          <Button variant="outline" type="button" disabled={saving} onClick={handleClose}>
            Hủy
          </Button>
          <Button type="submit" form="eqa-assign-round-form" disabled={saving || unchanged}>
            {saving ? "Đang lưu…" : "Lưu phân công"}
          </Button>
        </>
      }
    >
      <form id="eqa-assign-round-form" className="space-y-4" onSubmit={handleSubmit}>
        <div className="rounded-md border bg-muted/40 p-3 text-xs space-y-1">
          <p className="font-medium text-foreground">{round.program_name}</p>
          <p className="text-muted-foreground">Mã đợt: {round.round_code} · Hạn {round.due_date}</p>
          {round.assigned_by_name ? (
            <p className="text-muted-foreground">
              Phân công gần nhất bởi {round.assigned_by_name}
              {assignedTime ? ` lúc ${assignedTime}` : ""}
            </p>
          ) : null}
        </div>
        <fieldset className="space-y-2">
          <legend className="text-sm font-semibold">Người thực hiện</legend>
          <div className="space-y-1">
            <label className="block text-xs font-medium" htmlFor="eqa-assign-select">
              Nhân sự phụ trách
            </label>
            <Select
              id="eqa-assign-select"
              name="assigned_to"
              aria-describedby="eqa-assign-hint"
              value={assignedTo}
              onChange={(event) => setAssignedTo(event.target.value)}
            >
              <AssigneeOptions
                assignees={assignees}
                loading={assigneesLoading}
                hasError={assigneesError}
                currentId={round.assigned_to}
                currentName={round.assigned_to_name}
                currentCode={round.assigned_to_code}
              />
            </Select>
            <p id="eqa-assign-hint" className="text-xs text-muted-foreground">
              Chọn &ldquo;Chưa phân công&rdquo; để gỡ người phụ trách hiện tại. Mọi thay đổi được ghi vào nhật ký kiểm toán bất biến.
            </p>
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
