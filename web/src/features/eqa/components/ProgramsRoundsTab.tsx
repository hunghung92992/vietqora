import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, Loader2, Pencil, Plus, RefreshCw } from "lucide-react";
import { Link } from "react-router-dom";

import { RightDrawer } from "@/components/ui/right-drawer";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError } from "@/lib/api";
import { eqaApi } from "../api";
import type {
  EqaPermissions,
  EqaProgram,
  EqaRound,
  CreateProgramRequest,
  UpdateProgramRequest,
} from "../types";

const EMPTY_PROGRAMS: EqaProgram[] = [];
const EMPTY_ROUNDS: EqaRound[] = [];

function errorText(error: unknown): string {
  return error instanceof ApiError ? error.detail : error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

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
  const days = daysUntil(date);
  if (days < 0) return <Badge variant="destructive">Quá hạn {Math.abs(days)} ngày</Badge>;
  if (days <= 1) return <Badge variant="destructive">Còn {days} ngày</Badge>;
  if (days <= 5) return <Badge variant="warning">Còn {days} ngày</Badge>;
  return <span className="text-xs text-muted-foreground">Hạn {date}</span>;
}

export function ProgramsRoundsTab({ permissions }: { permissions: EqaPermissions }) {
  const { me, isSuperAdmin } = useAuth();
  const client = useQueryClient();
  const [programQuery, setProgramQuery] = React.useState("");
  const [department, setDepartment] = React.useState("");
  const [includeVoid, setIncludeVoid] = React.useState(false);
  const [programId, setProgramId] = React.useState("");
  const [drawer, setDrawer] = React.useState<"program" | "round" | null>(null);
  const [editingProgram, setEditingProgram] = React.useState<EqaProgram | null>(null);
  const [message, setMessage] = React.useState<string | null>(null);
  const [exporting, setExporting] = React.useState(false);
  const year = new Date().getFullYear();

  const programs = useQuery({
    queryKey: ["eqa", "programs", programQuery, department],
    queryFn: () => eqaApi.listPrograms({ q: programQuery || undefined, department: department || undefined }),
    enabled: Boolean(me) && !(isSuperAdmin && !me?.super_context),
  });
  const rounds = useQuery({
    queryKey: ["eqa", "rounds", programId, includeVoid],
    queryFn: () => eqaApi.listRounds({ program_id: programId || undefined, include_void: includeVoid }),
    enabled: Boolean(me) && !(isSuperAdmin && !me?.super_context),
  });
  const saveProgram = useMutation({
    mutationFn: async (form: HTMLFormElement) => {
      const department = form.department.value.trim();
      const programCode = form.program_code.value.trim();
      const common = {
        provider_name: form.provider.value.trim(),
        program_name: form.program_name.value.trim(),
        stat_method: form.stat_method.value,
        cycle_year: form.cycle_year.value ? Number(form.cycle_year.value) : undefined,
        is_active: form.is_active.checked,
      };
      if (editingProgram) {
        const data: UpdateProgramRequest = {
          ...common,
          department: department || null,
          program_code: programCode || null,
        };
        return eqaApi.updateProgram(editingProgram.id, data);
      }
      const data: CreateProgramRequest = {
        ...common,
        department: department || undefined,
        program_code: programCode || undefined,
        plan_meta_json: {},
      };
      return eqaApi.createProgram(data);
    },
    onSuccess: () => {
      setDrawer(null);
      setEditingProgram(null);
      setMessage("Đã lưu chương trình EQA.");
      void client.invalidateQueries({ queryKey: ["eqa", "programs"] });
    },
  });
  const createRound = useMutation({
    mutationFn: (body: { program_id: string; round_code: string; due_date: string; received_date?: string; analyzed_date?: string; report_received_date?: string }) => eqaApi.createRound(body),
    onSuccess: () => {
      setDrawer(null);
      setMessage("Đã tạo đợt mẫu EQA.");
      void client.invalidateQueries({ queryKey: ["eqa", "rounds"] });
    },
  });

  const handleExport = async () => {
    if (exporting) return;
    setExporting(true);
    setMessage(null);
    try {
      await eqaApi.exportAnnualPlanDocx(year);
      setMessage(`Đã tải kế hoạch ngoại kiểm năm ${year}.`);
    } catch (error) {
      setMessage(errorText(error));
    } finally {
      setExporting(false);
    }
  };

  const items = programs.data ?? EMPTY_PROGRAMS;
  const roundItems = rounds.data ?? EMPTY_ROUNDS;
  return (
    <div className="space-y-4">
      {message ? <Alert><AlertDescription>{message}</AlertDescription></Alert> : null}
      <div className="grid min-w-0 gap-4 overflow-hidden xl:grid-cols-2">
        <Card className="min-w-0">
          <CardHeader className="flex-row items-center justify-between space-y-0">
            <CardTitle>Chương trình ngoại kiểm</CardTitle>
            {permissions.canManagePrograms ? <Button size="sm" onClick={() => { setEditingProgram(null); setDrawer("program"); }}><Plus aria-hidden="true" /> Thêm chương trình</Button> : null}
          </CardHeader>
          <CardContent className="min-w-0 space-y-3">
            <form className="grid min-w-0 gap-2 sm:grid-cols-[minmax(0,1fr)_160px]" onSubmit={(event) => { event.preventDefault(); void programs.refetch(); }}>
              <label className="sr-only" htmlFor="eqa-program-search">Tìm chương trình</label>
              <Input id="eqa-program-search" value={programQuery} onChange={(event) => setProgramQuery(event.target.value)} placeholder="Tìm nhà cung cấp hoặc chương trình" type="search" />
              <Select aria-label="Lọc theo khoa" value={department} onChange={(event) => setDepartment(event.target.value)}><option value="">Tất cả khoa</option><option value="Hóa sinh">Hóa sinh</option><option value="Huyết học">Huyết học</option><option value="Vi sinh">Vi sinh</option></Select>
            </form>
            {programs.isError ? <Alert variant="destructive"><AlertDescription>{errorText(programs.error)}</AlertDescription></Alert> : null}
            <div className="relative max-w-full overflow-x-auto rounded-md border" tabIndex={0} role="region" aria-label="Danh sách chương trình EQA">
              <table className="w-full min-w-[620px] text-sm" aria-busy={programs.isPending}>
                <caption className="sr-only">Danh sách chương trình ngoại kiểm EQA</caption>
                <thead className="bg-muted/50 text-left"><tr><th scope="col" className="px-3 py-2">Chương trình</th><th scope="col" className="px-3 py-2">Khoa</th><th scope="col" className="px-3 py-2">Năm</th><th scope="col" className="px-3 py-2">Trạng thái</th>{permissions.canManagePrograms ? <th scope="col" className="relative px-3 py-2"><span className="sr-only">Thao tác</span></th> : null}</tr></thead>
                <tbody>{programs.isPending ? <tr><td colSpan={permissions.canManagePrograms ? 5 : 4} className="px-3 py-8 text-center text-muted-foreground"><span className="inline-flex items-center gap-2" role="status"><Loader2 className="size-4 animate-spin" aria-hidden="true" />Đang tải chương trình…</span></td></tr> : items.length === 0 ? <tr><td colSpan={permissions.canManagePrograms ? 5 : 4} className="px-3 py-8 text-center text-muted-foreground">Chưa có chương trình phù hợp.</td></tr> : items.map((item) => <tr key={item.id} className="border-t"><td className="px-3 py-2"><p className="font-medium">{item.program_name}</p><p className="text-xs text-muted-foreground">{item.provider_name}</p></td><td className="px-3 py-2">{item.department ?? "—"}</td><td className="px-3 py-2 tabular-nums">{item.cycle_year ?? "—"}</td><td className="px-3 py-2"><Badge variant={item.is_active ? "success" : "secondary"}>{item.is_active ? "Đang dùng" : "Tạm dừng"}</Badge></td>{permissions.canManagePrograms ? <td className="px-3 py-2 text-right"><Button variant="ghost" size="icon" aria-label={`Sửa ${item.program_name}`} onClick={() => { setEditingProgram(item); setDrawer("program"); }}><Pencil aria-hidden="true" /></Button></td> : null}</tr>)}</tbody>
              </table>
            </div>
          </CardContent>
        </Card>

        <Card className="min-w-0">
          <CardHeader className="flex-row flex-wrap items-center justify-between gap-2 space-y-0"><CardTitle>Đợt mẫu EQA</CardTitle><div className="flex flex-wrap gap-2">{!permissions.isViewer ? <Button variant="outline" size="sm" disabled={exporting} onClick={() => void handleExport()}><Download aria-hidden="true" /> {exporting ? "Đang tải…" : `Kế hoạch ${year}`}</Button> : null}{permissions.canManagePrograms ? <Button size="sm" onClick={() => setDrawer("round")}><Plus aria-hidden="true" /> Tạo đợt</Button> : null}</div></CardHeader>
          <CardContent className="min-w-0 space-y-3">
            <div className="grid min-w-0 gap-2 sm:grid-cols-[minmax(0,1fr)_auto]"><Select aria-label="Lọc theo chương trình" value={programId} onChange={(event) => setProgramId(event.target.value)}><option value="">Tất cả chương trình</option>{items.map((item) => <option key={item.id} value={item.id}>{item.program_name}</option>)}</Select><label className="flex min-w-0 flex-wrap items-center gap-2 rounded-md border px-3 py-2 text-xs"><input type="checkbox" checked={includeVoid} onChange={(event) => setIncludeVoid(event.target.checked)} /> <span>Hiện đợt đã hủy</span></label></div>
            {rounds.isError ? <Alert variant="destructive"><AlertDescription>{errorText(rounds.error)}</AlertDescription></Alert> : null}
            <div className="relative max-w-full overflow-x-auto rounded-md border" tabIndex={0} role="region" aria-label="Danh sách đợt mẫu EQA">
              <table className="w-full min-w-[680px] text-sm" aria-busy={rounds.isPending}>
                <caption className="sr-only">Danh sách đợt mẫu ngoại kiểm EQA</caption>
                <thead className="bg-muted/50 text-left"><tr><th scope="col" className="px-3 py-2">Đợt mẫu</th><th scope="col" className="px-3 py-2">Chương trình</th><th scope="col" className="px-3 py-2">Hạn báo cáo</th><th scope="col" className="px-3 py-2">KQ</th><th scope="col" className="relative px-3 py-2"><span className="sr-only">Mở</span></th></tr></thead>
                <tbody>{rounds.isPending ? <tr><td colSpan={5} className="px-3 py-8 text-center text-muted-foreground"><span className="inline-flex items-center gap-2" role="status"><Loader2 className="size-4 animate-spin" aria-hidden="true" />Đang tải đợt mẫu…</span></td></tr> : roundItems.length === 0 ? <tr><td colSpan={5} className="px-3 py-8 text-center text-muted-foreground">Chưa có đợt mẫu phù hợp.</td></tr> : roundItems.map((item) => <tr key={item.id} className="border-t"><td className="px-3 py-2"><Link className="font-medium text-primary hover:underline" to={`?tab=results&round=${item.id}`}>{item.round_code}</Link><p className="text-xs text-muted-foreground">{phaseLabel(item.phase)}</p></td><td className="px-3 py-2">{item.program_name}</td><td className="px-3 py-2"><DueBadge date={item.due_date} phase={item.phase} /></td><td className="px-3 py-2 tabular-nums">{item.sample_count} mẫu · {item.fail_count} lỗi</td><td className="px-3 py-2 text-right"><Button asChild variant="outline" size="sm"><Link to={`?tab=results&round=${item.id}`}><RefreshCw aria-hidden="true" /> Kết quả</Link></Button></td></tr>)}</tbody>
              </table>
            </div>
          </CardContent>
        </Card>
      </div>

      <ProgramDrawer key={`${editingProgram?.id ?? "new"}-${drawer === "program" ? "open" : "closed"}`} open={drawer === "program"} program={editingProgram} saving={saveProgram.isPending} error={saveProgram.error} onClose={() => { setDrawer(null); setEditingProgram(null); }} onSubmit={(form) => saveProgram.mutate(form)} />
      <RoundDrawer key={`round-${drawer === "round" ? "open" : "closed"}`} open={drawer === "round"} programs={items} saving={createRound.isPending} error={createRound.error} onClose={() => setDrawer(null)} onSubmit={(body) => createRound.mutate(body)} />
    </div>
  );
}

function ProgramDrawer({ open, program, saving, error, onClose, onSubmit }: { open: boolean; program: EqaProgram | null; saving: boolean; error: unknown; onClose: () => void; onSubmit: (form: HTMLFormElement) => void }) {
  return <RightDrawer open={open} onClose={onClose} title={program ? "Sửa chương trình EQA" : "Thêm chương trình EQA"} description="Thông tin nhà cung cấp và kế hoạch ngoại kiểm." preventClose={saving} footer={<><Button variant="outline" type="button" onClick={onClose}>Hủy</Button><Button type="submit" form="eqa-program-form" disabled={saving}>{saving ? "Đang lưu…" : "Lưu chương trình"}</Button></>}><form id="eqa-program-form" className="space-y-3" onSubmit={(event) => { event.preventDefault(); onSubmit(event.currentTarget); }}><fieldset className="space-y-3"><legend className="text-sm font-semibold">Thông tin chương trình</legend><label className="block space-y-1 text-xs font-medium">Nhà cung cấp<Input name="provider" required defaultValue={program?.provider_name ?? ""} /></label><label className="block space-y-1 text-xs font-medium">Tên chương trình<Input name="program_name" required defaultValue={program?.program_name ?? ""} /></label><div className="grid gap-3 sm:grid-cols-2"><label className="block space-y-1 text-xs font-medium">Khoa<Input name="department" defaultValue={program?.department ?? ""} /></label><label className="block space-y-1 text-xs font-medium">Mã chương trình<Input name="program_code" defaultValue={program?.program_code ?? ""} /></label></div><div className="grid gap-3 sm:grid-cols-2"><label className="block space-y-1 text-xs font-medium">Phương pháp<Select name="stat_method" defaultValue={program?.stat_method ?? "ISO_13528"}><option value="ISO_13528">ISO 13528</option><option value="XN.QTQL.016">XN.QTQL.016</option></Select></label><label className="block space-y-1 text-xs font-medium">Năm<Input name="cycle_year" type="number" min="2000" max="2200" defaultValue={program?.cycle_year ?? new Date().getFullYear()} /></label></div><label className="flex items-center gap-2 text-sm"><input name="is_active" type="checkbox" defaultChecked={program?.is_active ?? true} /> Đang sử dụng</label></fieldset>{error ? <Alert variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert> : null}</form></RightDrawer>;
}

function RoundDrawer({ open, programs, saving, error, onClose, onSubmit }: { open: boolean; programs: EqaProgram[]; saving: boolean; error: unknown; onClose: () => void; onSubmit: (body: { program_id: string; round_code: string; due_date: string; received_date?: string; analyzed_date?: string; report_received_date?: string }) => void }) {
  return <RightDrawer open={open} onClose={onClose} title="Tạo đợt mẫu EQA" description="Đợt mới bắt đầu ở giai đoạn tiếp nhận mẫu." preventClose={saving} footer={<><Button variant="outline" type="button" onClick={onClose}>Hủy</Button><Button type="submit" form="eqa-round-form" disabled={saving}>{saving ? "Đang tạo…" : "Tạo đợt mẫu"}</Button></>}><form id="eqa-round-form" className="space-y-3" onSubmit={(event) => { event.preventDefault(); const form = event.currentTarget; onSubmit({ program_id: form.program_id.value, round_code: form.round_code.value.trim(), due_date: form.due_date.value, received_date: form.received_date.value || undefined, analyzed_date: form.analyzed_date.value || undefined, report_received_date: form.report_received_date.value || undefined }); }}><fieldset className="space-y-3"><legend className="text-sm font-semibold">Thông tin đợt</legend><label className="block space-y-1 text-xs font-medium">Chương trình<Select name="program_id" required defaultValue={programs[0]?.id ?? ""}><option value="">Chọn chương trình</option>{programs.map((item) => <option key={item.id} value={item.id}>{item.program_name}</option>)}</Select></label><label className="block space-y-1 text-xs font-medium">Mã đợt<Input name="round_code" required placeholder="EQA-2026-R01" /></label><label className="block space-y-1 text-xs font-medium">Hạn báo cáo<Input name="due_date" required type="date" /></label><div className="grid gap-3 sm:grid-cols-3"><label className="block space-y-1 text-xs font-medium">Nhận mẫu<Input name="received_date" type="date" /></label><label className="block space-y-1 text-xs font-medium">Phân tích<Input name="analyzed_date" type="date" /></label><label className="block space-y-1 text-xs font-medium">Nhận báo cáo<Input name="report_received_date" type="date" /></label></div></fieldset>{error ? <Alert variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert> : null}</form></RightDrawer>;
}
