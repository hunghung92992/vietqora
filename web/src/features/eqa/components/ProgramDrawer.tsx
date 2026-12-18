import * as React from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import type {
  CreateProgramRequest,
  EqaProgram,
  UpdateProgramRequest,
} from "../types";
import { eqaErrorText } from "./assigneeUi";

export function ProgramDrawer({
  open,
  program,
  saving,
  error,
  onClose,
  onSubmit,
}: {
  open: boolean;
  program: EqaProgram | null;
  saving: boolean;
  error: unknown;
  onClose: () => void;
  onSubmit: (payload: CreateProgramRequest | UpdateProgramRequest) => void;
}) {
  const handleSubmit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const read = (name: string) =>
      (form.elements.namedItem(name) as HTMLInputElement | HTMLSelectElement).value.trim();
    const isActive = (form.elements.namedItem("is_active") as HTMLInputElement).checked;
    const department = read("department");
    const programCode = read("program_code");
    const cycleYearRaw = read("cycle_year");
    const common = {
      provider_name: read("provider"),
      program_name: read("program_name"),
      stat_method: read("stat_method"),
      cycle_year: cycleYearRaw ? Number(cycleYearRaw) : undefined,
      is_active: isActive,
    };
    if (program) {
      onSubmit({
        ...common,
        department: department || null,
        program_code: programCode || null,
      });
      return;
    }
    onSubmit({
      ...common,
      department: department || undefined,
      program_code: programCode || undefined,
      plan_meta_json: {},
    });
  };

  const handleClose = () => {
    if (saving) return;
    onClose();
  };

  return (
    <RightDrawer
      open={open}
      onClose={handleClose}
      title={program ? "Sửa chương trình EQA" : "Thêm chương trình EQA"}
      description="Thông tin nhà cung cấp và kế hoạch ngoại kiểm."
      preventClose={saving}
      footer={
        <>
          <Button variant="outline" type="button" disabled={saving} onClick={handleClose}>
            Hủy
          </Button>
          <Button type="submit" form="eqa-program-form" disabled={saving}>
            {saving ? "Đang lưu…" : "Lưu chương trình"}
          </Button>
        </>
      }
    >
      <form id="eqa-program-form" className="space-y-3" onSubmit={handleSubmit}>
        <fieldset className="space-y-3">
          <legend className="text-sm font-semibold">Thông tin chương trình</legend>
          <div className="space-y-1">
            <label className="block text-xs font-medium" htmlFor="eqa-prog-provider">
              Nhà cung cấp
            </label>
            <Input
              id="eqa-prog-provider"
              name="provider"
              required
              defaultValue={program?.provider_name ?? ""}
            />
          </div>
          <div className="space-y-1">
            <label className="block text-xs font-medium" htmlFor="eqa-prog-name">
              Tên chương trình
            </label>
            <Input
              id="eqa-prog-name"
              name="program_name"
              required
              defaultValue={program?.program_name ?? ""}
            />
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-prog-dept">
                Khoa
              </label>
              <Input
                id="eqa-prog-dept"
                name="department"
                defaultValue={program?.department ?? ""}
              />
            </div>
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-prog-code">
                Mã chương trình
              </label>
              <Input
                id="eqa-prog-code"
                name="program_code"
                defaultValue={program?.program_code ?? ""}
              />
            </div>
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-prog-method">
                Phương pháp
              </label>
              <Select
                id="eqa-prog-method"
                name="stat_method"
                defaultValue={program?.stat_method ?? "ISO_13528"}
              >
                <option value="ISO_13528">ISO 13528</option>
                <option value="XN.QTQL.016">XN.QTQL.016</option>
              </Select>
            </div>
            <div className="space-y-1">
              <label className="block text-xs font-medium" htmlFor="eqa-prog-year">
                Năm
              </label>
              <Input
                id="eqa-prog-year"
                name="cycle_year"
                type="number"
                min="2000"
                max="2100"
                defaultValue={program?.cycle_year ?? new Date().getFullYear()}
              />
            </div>
          </div>
          <label className="flex items-center gap-2 text-sm">
            <input name="is_active" type="checkbox" defaultChecked={program?.is_active ?? true} />
            <span>Đang sử dụng</span>
          </label>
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
