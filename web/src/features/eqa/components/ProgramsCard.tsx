import { Loader2, Pencil, Plus } from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { EqaPermissions, EqaProgram } from "../types";
import { eqaErrorText } from "./assigneeUi";

const DEPARTMENT_LABELS: Record<string, string> = {
  BIOCHEMISTRY: "Hóa sinh",
  HEMATOLOGY: "Huyết học",
  MICROBIOLOGY: "Vi sinh",
  IMMUNOLOGY: "Miễn dịch",
  MOLECULAR: "Sinh học phân tử",
};

function formatDepartmentLabel(department: string | null): string {
  if (!department) return "—";
  return DEPARTMENT_LABELS[department.trim().toUpperCase()] ?? department;
}

export function ProgramsCard({
  items,
  loading,
  error,
  permissions,
  programQuery,
  department,
  onQueryChange,
  onDepartmentChange,
  onSearchSubmit,
  onAdd,
  onEdit,
}: {
  items: EqaProgram[];
  loading: boolean;
  error: unknown;
  permissions: EqaPermissions;
  programQuery: string;
  department: string;
  onQueryChange: (value: string) => void;
  onDepartmentChange: (value: string) => void;
  onSearchSubmit: () => void;
  onAdd: () => void;
  onEdit: (program: EqaProgram) => void;
}) {
  const cols = permissions.canManagePrograms ? 5 : 4;
  return (
    <Card className="min-w-0">
      <CardHeader className="flex-row flex-wrap items-center justify-between gap-2 space-y-0">
        <CardTitle>Chương trình ngoại kiểm</CardTitle>
        {permissions.canManagePrograms ? (
          <Button size="sm" onClick={onAdd}>
            <Plus aria-hidden="true" /> Thêm chương trình
          </Button>
        ) : null}
      </CardHeader>
      <CardContent className="min-w-0 space-y-3">
        <form
          className="grid min-w-0 gap-2 sm:grid-cols-[minmax(0,1fr)_160px]"
          onSubmit={(event) => {
            event.preventDefault();
            onSearchSubmit();
          }}
        >
          <label className="sr-only" htmlFor="eqa-program-search">
            Tìm chương trình
          </label>
          <Input
            id="eqa-program-search"
            value={programQuery}
            onChange={(event) => onQueryChange(event.target.value)}
            placeholder="Tìm nhà cung cấp hoặc chương trình"
            type="search"
          />
          <Select
            aria-label="Lọc theo khoa"
            value={department}
            onChange={(event) => onDepartmentChange(event.target.value)}
          >
            <option value="">Tất cả khoa</option>
            <option value="Hóa sinh">Hóa sinh</option>
            <option value="Huyết học">Huyết học</option>
            <option value="Vi sinh">Vi sinh</option>
          </Select>
        </form>
        {error ? (
          <Alert variant="destructive" role="alert">
            <AlertDescription>{eqaErrorText(error)}</AlertDescription>
          </Alert>
        ) : null}
        <div
          className="relative max-w-full overflow-x-auto rounded-md border"
          tabIndex={0}
          role="region"
          aria-label="Danh sách chương trình EQA"
        >
          <table className="w-full min-w-[580px] text-sm" aria-busy={loading}>
            <caption className="sr-only">Danh sách chương trình ngoại kiểm EQA</caption>
            <thead className="bg-muted/50 text-left">
              <tr>
                <th scope="col" className="px-3 py-2">Chương trình</th>
                <th scope="col" className="px-3 py-2">Khoa</th>
                <th scope="col" className="px-3 py-2 text-right">Năm</th>
                <th scope="col" className="px-3 py-2">Trạng thái</th>
                {permissions.canManagePrograms ? (
                  <th scope="col" className="relative px-3 py-2">
                    <span className="sr-only">Thao tác</span>
                  </th>
                ) : null}
              </tr>
            </thead>
            <tbody>
              {loading ? (
                <tr>
                  <td colSpan={cols} className="px-3 py-8 text-center text-muted-foreground">
                    <span className="inline-flex items-center gap-2" role="status">
                      <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                      Đang tải chương trình…
                    </span>
                  </td>
                </tr>
              ) : items.length === 0 ? (
                <tr>
                  <td colSpan={cols} className="px-3 py-8 text-center text-muted-foreground">
                    Chưa có chương trình phù hợp.
                  </td>
                </tr>
              ) : (
                items.map((item) => (
                  <tr key={item.id} className="border-t">
                    <td className="px-3 py-2">
                      <p className="font-medium">{item.program_name}</p>
                      <p className="text-xs text-muted-foreground">{item.provider_name}</p>
                    </td>
                    <td className="px-3 py-2">{formatDepartmentLabel(item.department)}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{item.cycle_year ?? "—"}</td>
                    <td className="px-3 py-2">
                      <Badge variant={item.is_active ? "success" : "secondary"}>
                        {item.is_active ? "Đang dùng" : "Tạm dừng"}
                      </Badge>
                    </td>
                    {permissions.canManagePrograms ? (
                      <td className="px-3 py-2 text-right">
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={`Sửa ${item.program_name}`}
                          onClick={() => onEdit(item)}
                        >
                          <Pencil aria-hidden="true" />
                        </Button>
                      </td>
                    ) : null}
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}
