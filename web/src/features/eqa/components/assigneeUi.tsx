import { Badge } from "@/components/ui/badge";
import { ApiError } from "@/lib/api";
import type { EqaAssigneeOption } from "../types";

export function formatAssigneeLabel(
  name: string | null | undefined,
  code: string | null | undefined,
  showCode = true,
): string {
  const cleanName = name?.trim();
  if (!cleanName) return "Chưa phân công";
  const cleanCode = code?.trim();
  return showCode && cleanCode ? `${cleanName} · ${cleanCode}` : cleanName;
}

export function eqaErrorText(error: unknown): string {
  return error instanceof ApiError
    ? error.detail
    : error instanceof Error
      ? error.message
      : "Không thể hoàn tất thao tác.";
}

export function AssigneeOptions({
  assignees,
  loading = false,
  hasError = false,
  currentId,
  currentName,
  currentCode,
}: {
  assignees: EqaAssigneeOption[];
  loading?: boolean;
  hasError?: boolean;
  currentId?: string | null;
  currentName?: string | null;
  currentCode?: string | null;
}) {
  const missingCurrent = Boolean(
    currentId && !assignees.some((item) => item.id === currentId),
  );
  return (
    <>
      <option value="">Chưa phân công</option>
      {missingCurrent && currentId ? (
        <option value={currentId}>
          {loading || hasError
            ? formatAssigneeLabel(currentName, currentCode, true)
            : `${formatAssigneeLabel(currentName, currentCode, true)} · Ngừng hoạt động`}
        </option>
      ) : null}
      {assignees.map((person) => (
        <option key={person.id} value={person.id}>
          {formatAssigneeLabel(person.full_name, person.employee_code, true)}
        </option>
      ))}
    </>
  );
}

export function AssigneeCell({
  assignedTo,
  name,
  code,
  currentUserId,
  showCode,
}: {
  assignedTo: string | null;
  name: string | null;
  code: string | null;
  currentUserId: string | undefined;
  showCode: boolean;
}) {
  if (!name) {
    return <span className="text-xs text-muted-foreground">Chưa phân công</span>;
  }
  const isMine = Boolean(assignedTo && currentUserId && assignedTo === currentUserId);
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <span className="font-medium">{formatAssigneeLabel(name, code, showCode)}</span>
      {isMine ? <Badge variant="outline">Của tôi</Badge> : null}
    </div>
  );
}
