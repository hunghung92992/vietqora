import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, FileArchive, FileCheck2, LockKeyhole, RotateCcw, ShieldAlert, Upload, UserCheck } from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { RightDrawer } from "@/components/ui/right-drawer";
import { ApiError, apiClient } from "@/lib/api";
import { uploadEvidenceFileTwoStep, validateEvidenceFile } from "@/lib/file-upload";
import { eqaApi } from "../api";
import type { EqaPermissions, EqaRound } from "../types";
import { AssignRoundDrawer } from "./AssignRoundDrawer";
import { formatAssigneeLabel } from "./assigneeUi";

const SLOTS = [
  ["NOTICE_GUIDANCE", "Thông báo & hướng dẫn"],
  ["PHASE_A_SUBMISSION", "Phiếu trả kết quả Giai đoạn A"],
  ["PHASE_B_PEER_REPORT", "Báo cáo Peer Group Giai đoạn B"],
  ["REVIEW_FORM_CORRECTION_EVIDENCE", "Phiếu xem xét & minh chứng khắc phục"],
] as const;
type SlotCode = (typeof SLOTS)[number][0];

function errorText(error: unknown): string {
  return error instanceof ApiError ? error.detail : error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}
function fieldText(value: unknown): string { return typeof value === "string" ? value : ""; }
function phaseLabel(phase: EqaRound["phase"]): string { return phase === "PHASE_A_SUBMIT" ? "Giai đoạn A · Nộp kết quả" : phase === "PHASE_B_EVAL" ? "Giai đoạn B · Đánh giá" : phase === "LOCKED" ? "Đã khóa" : "Đã hủy"; }

export function ReviewEvidenceTab({ roundId, round, roundError, permissions }: { roundId: string; round: EqaRound | null; roundError?: unknown; permissions: EqaPermissions }) {
  const client = useQueryClient();
  const [dialog, setDialog] = React.useState<"phase-b" | "lock" | "void" | "reopen" | null>(null);
  const [assignOpen, setAssignOpen] = React.useState(false);
  const [evidenceSlot, setEvidenceSlot] = React.useState<SlotCode | null>(null);
  const [message, setMessage] = React.useState<string | null>(null);
  const [exportBusy, setExportBusy] = React.useState<"docx" | "zip" | null>(null);
  const [exportError, setExportError] = React.useState<string | null>(null);
  const review = useQuery({ queryKey: ["eqa", "review-form", roundId], queryFn: () => eqaApi.getReviewForm(roundId), enabled: Boolean(roundId) });
  const statistics = useQuery({ queryKey: ["eqa", "statistics", roundId], queryFn: () => eqaApi.getStatistics(roundId), enabled: Boolean(roundId) });
  const files = useQuery({ queryKey: ["eqa", "evidence", roundId], queryFn: () => apiClient.listCommittedFiles("MOD-011", roundId), enabled: Boolean(roundId) });
  const assignees = useQuery({ queryKey: ["eqa", "assignees"], queryFn: eqaApi.listAssignees, enabled: Boolean(roundId) && permissions.canAssign });
  const reassign = useMutation({
    mutationFn: ({ id, assignedTo }: { id: string; assignedTo: string | null }) => eqaApi.updateRoundAssignee(id, assignedTo),
    onSuccess: (updated) => {
      setAssignOpen(false);
      setMessage(updated.assigned_to_name ? `Đã phân công ${updated.assigned_to_name} cho đợt ${updated.round_code}.` : `Đã gỡ phân công đợt ${updated.round_code}.`);
      void client.invalidateQueries({ queryKey: ["eqa", "round", updated.id] });
      void client.invalidateQueries({ queryKey: ["eqa", "review-form", updated.id] });
      void client.invalidateQueries({ queryKey: ["eqa", "rounds"] });
    },
  });
  const lifecycle = useMutation({
    mutationFn: async (input: { action: "phase-b" | "lock" | "void" | "reopen"; reason?: string }) => {
      if (input.action === "phase-b") return eqaApi.moveToEvaluation(roundId);
      if (input.action === "lock") return eqaApi.lockRound(roundId, { approval_note: input.reason });
      if (input.action === "void") return eqaApi.voidRound(roundId, { reason: input.reason ?? "" });
      return eqaApi.reopenRound(roundId, { reason: input.reason ?? "" });
    },
    onSuccess: (updated) => { setDialog(null); setMessage(`Đợt ${updated.round_code} đã chuyển sang trạng thái ${phaseLabel(updated.phase)}.`); void client.invalidateQueries({ queryKey: ["eqa", "round", updated.id] }); void client.invalidateQueries({ queryKey: ["eqa", "review-form", updated.id] }); void client.invalidateQueries({ queryKey: ["eqa", "statistics", updated.id] }); void client.invalidateQueries({ queryKey: ["eqa", "rounds"] }); },
  });
  React.useEffect(() => {
    setMessage(null);
    setExportError(null);
    setAssignOpen(false);
    setDialog(null);
    setEvidenceSlot(null);
    reassign.reset();
    lifecycle.reset();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [roundId]);
  const locked = !round || round.phase === "LOCKED" || round.phase === "VOID";
  if (!roundId) return <Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Chọn một đợt mẫu để mở Phiếu xem xét và bằng chứng.</CardContent></Card>;
  if (roundError) return <Alert variant="destructive" role="alert"><AlertDescription>{errorText(roundError)}</AlertDescription></Alert>;
  if (!round) return <Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Đang tải thông tin đợt mẫu…</CardContent></Card>;
  const reviewData = review.data ?? {};
  const fileItems = files.data?.items ?? [];
  const submitAction = (reason: string) => { const action = dialog; if (!action) return; lifecycle.mutate({ action, reason }); };
  const downloadDocx = async () => { setExportBusy("docx"); setExportError(null); try { await eqaApi.exportRoundReviewDocx(round.id, round.round_code); } catch (reason) { setExportError(errorText(reason)); } finally { setExportBusy(null); } };
  const downloadZip = async () => { setExportBusy("zip"); setExportError(null); try { await downloadEvidenceZip(round, fileItems, setMessage); } catch (reason) { setExportError(errorText(reason)); } finally { setExportBusy(null); } };
  return <div className="space-y-4">
    {message ? <Alert role="status"><AlertDescription>{message}</AlertDescription></Alert> : null}
    {review.isError || statistics.isError || files.isError || assignees.isError ? <Alert variant="destructive" role="alert"><AlertDescription>{errorText(review.error ?? statistics.error ?? files.error ?? assignees.error)}</AlertDescription></Alert> : null}
    {exportError ? <Alert variant="destructive" role="alert"><AlertDescription>{exportError}</AlertDescription></Alert> : null}
    <Card>
      <CardHeader className="flex-row flex-wrap items-start justify-between gap-3 space-y-0"><div><CardTitle>Phiếu xem xét XN.QTQL.016-BM.01</CardTitle><p className="mt-1 text-xs text-muted-foreground">{round.round_code} · {round.program_name} · {phaseLabel(round.phase)}</p></div><Badge variant={round.phase === "LOCKED" ? "default" : round.phase === "VOID" ? "destructive" : "secondary"}>{round.phase === "LOCKED" && <LockKeyhole className="mr-1 size-3" aria-hidden="true" />}{phaseLabel(round.phase)}</Badge></CardHeader>
      <CardContent className="space-y-4"><div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5"><Summary label="Mã phiếu" value={fieldText(reviewData.form_code) || "XN.QTQL.016-BM.01"} /><Summary label="Người thực hiện" value={formatAssigneeLabel(round.assigned_to_name, round.assigned_to_code, permissions.canAssign)} hint={round.assigned_by_name ? `Phân công bởi ${round.assigned_by_name}` : undefined} /><Summary label="Ngày nhận mẫu" value={fieldText(reviewData.received_date) || "—"} /><Summary label="Ngày phân tích" value={fieldText(reviewData.analyzed_date) || "—"} /><Summary label="Ngày nhận báo cáo" value={fieldText(reviewData.report_received_date) || "—"} /></div><div className="rounded-md border bg-muted/30 p-3 text-sm"><strong>Hai tầng Peer Group:</strong> Tất cả phương pháp và cùng thiết bị. {round.phase === "VOID" ? <span className="text-destructive">Đợt đã hủy nên không được tính vào thống kê.</span> : null}</div><div className="flex flex-wrap gap-2">{permissions.canAssign && !locked ? <Button variant="outline" size="sm" onClick={() => { reassign.reset(); setAssignOpen(true); }}><UserCheck aria-hidden="true" /> Phân công</Button> : null}{permissions.canApproveOrVoid && round.phase === "PHASE_A_SUBMIT" ? <Button size="sm" onClick={() => { lifecycle.reset(); setDialog("phase-b"); }}><FileCheck2 aria-hidden="true" /> Chuyển Giai đoạn B</Button> : null}{permissions.canApproveOrVoid && round.phase === "PHASE_B_EVAL" ? <Button size="sm" onClick={() => { lifecycle.reset(); setDialog("lock"); }}><LockKeyhole aria-hidden="true" /> Phê duyệt & khóa đợt</Button> : null}{permissions.canApproveOrVoid && !locked ? <Button variant="destructive" size="sm" onClick={() => { lifecycle.reset(); setDialog("void"); }}><ShieldAlert aria-hidden="true" /> Hủy đợt</Button> : null}{permissions.canReopen && round.phase === "LOCKED" ? <Button variant="outline" size="sm" onClick={() => { lifecycle.reset(); setDialog("reopen"); }}><RotateCcw aria-hidden="true" /> Mở khóa ngược</Button> : null}<Button variant="outline" size="sm" disabled={round.phase === "VOID" || exportBusy !== null} onClick={() => void downloadDocx()}><Download aria-hidden="true" /> {exportBusy === "docx" ? "Đang tải…" : "Tải phiếu .docx"}</Button><Button variant="outline" size="sm" disabled={fileItems.length === 0 || exportBusy !== null} onClick={() => void downloadZip()}><FileArchive aria-hidden="true" /> {exportBusy === "zip" ? "Đang đóng gói…" : "Đóng gói .zip"}</Button></div>{round.integrity_hash ? <p className="break-all rounded-md border border-purple-200 bg-purple-50 p-3 font-mono text-xs text-purple-900">Mã toàn vẹn SHA-256: {round.integrity_hash}</p> : null}</CardContent>
    </Card>
    <EvidenceGrid files={fileItems} loading={files.isPending} canUpload={!locked && !permissions.isViewer} onUpload={(slot) => setEvidenceSlot(slot)} onRefresh={() => void client.invalidateQueries({ queryKey: ["eqa", "evidence", roundId] })} />
    <LifecycleDialog open={dialog !== null} action={dialog} busy={lifecycle.isPending} error={lifecycle.error} onClose={() => { lifecycle.reset(); setDialog(null); }} onConfirm={submitAction} />
    {assignOpen ? <AssignRoundDrawer key={`review-assign-${round.id}`} open round={round} assignees={assignees.data ?? []} assigneesLoading={assignees.isPending} assigneesError={assignees.isError} saving={reassign.isPending} error={reassign.error} onClose={() => { if (reassign.isPending) return; reassign.reset(); setAssignOpen(false); }} onSubmit={(id, assignedTo) => reassign.mutate({ id, assignedTo })} /> : null}
    <EvidenceDrawer open={evidenceSlot !== null} slot={evidenceSlot} roundId={round.id} onClose={() => setEvidenceSlot(null)} onUploaded={() => { setEvidenceSlot(null); setMessage("Đã tải và xác nhận tệp bằng chứng."); void client.invalidateQueries({ queryKey: ["eqa", "evidence", roundId] }); }} />
  </div>;
}

function Summary({ label, value, hint }: { label: string; value: string; hint?: string }) { return <div className="rounded-md border p-3"><p className="text-xs text-muted-foreground">{label}</p><p className="mt-1 text-sm font-medium">{value}</p>{hint ? <p className="mt-0.5 text-[11px] text-muted-foreground">{hint}</p> : null}</div>; }
function EvidenceGrid({ files, loading, canUpload, onUpload, onRefresh }: { files: Array<{ id: string; slot_code: string | null; file_name: string; file_size_bytes: number; sha256: string }>; loading: boolean; canUpload: boolean; onUpload: (slot: SlotCode) => void; onRefresh: () => void }) {
  return <Card><CardHeader className="flex-row items-center justify-between space-y-0"><CardTitle>Bằng chứng lưu trữ S3</CardTitle><Button variant="ghost" size="sm" onClick={onRefresh}>Làm mới</Button></CardHeader><CardContent><div className="grid gap-3 md:grid-cols-2">{SLOTS.map(([code, label]) => { const items = files.filter((file) => file.slot_code === code); return <div key={code} className="rounded-md border p-3"><div className="flex items-start justify-between gap-2"><div><p className="text-sm font-medium">{label}</p><p className="text-xs text-muted-foreground">{code}</p></div>{canUpload ? <Button variant="outline" size="sm" onClick={() => onUpload(code)}><Upload aria-hidden="true" /> Tải lên</Button> : null}</div>{loading ? <p className="mt-3 text-xs text-muted-foreground" role="status">Đang tải tệp…</p> : items.length === 0 ? <p className="mt-3 text-xs text-muted-foreground">Chưa có tệp.</p> : <ul className="mt-3 space-y-2">{items.map((file) => <li key={file.id} className="flex items-center justify-between gap-2 text-xs"><span className="min-w-0 truncate" title={file.file_name}>{file.file_name}</span><FileDownload file={file} /></li>)}</ul>}</div>; })}</div></CardContent></Card>;
}
function FileDownload({ file }: { file: { id: string; file_name: string } }) { const [busy, setBusy] = React.useState(false); const [error, setError] = React.useState<string | null>(null); const download = async () => { setBusy(true); setError(null); try { const result = await apiClient.getFileDownloadUrl(file.id); window.open(result.download_url, "_blank", "noopener,noreferrer"); } catch (reason) { setError(errorText(reason)); } finally { setBusy(false); } }; return <span className="flex items-center gap-1">{error ? <span role="alert" className="max-w-48 text-right text-[11px] text-destructive">{error}</span> : null}<Button variant="ghost" size="icon" aria-label={`Tải ${file.file_name}`} disabled={busy} onClick={() => void download()}><Download aria-hidden="true" /></Button></span>; }

function LifecycleDialog({ open, action, busy, error, onClose, onConfirm }: { open: boolean; action: "phase-b" | "lock" | "void" | "reopen" | null; busy: boolean; error: unknown; onClose: () => void; onConfirm: (reason: string) => void }) {
  const [reason, setReason] = React.useState(""); const [validationError, setValidationError] = React.useState<string | null>(null); React.useEffect(() => { if (!open) { setReason(""); setValidationError(null); } }, [open]); if (!action) return null;
  const needsReason = action !== "phase-b"; const title = action === "phase-b" ? "Chuyển sang Giai đoạn B?" : action === "lock" ? "Phê duyệt và khóa đợt?" : action === "void" ? "Hủy đợt EQA?" : "Mở khóa ngược đợt EQA?";
  const confirm = async () => { if (needsReason && !reason.trim()) { setValidationError(action === "lock" ? "Nhập ghi chú phê duyệt trước khi khóa đợt." : "Nhập lý do trước khi xác nhận."); return; } setValidationError(null); onConfirm(reason.trim()); };
  return <ConfirmDialog open={open} onClose={onClose} onConfirm={confirm} busy={busy} destructive={action === "void" || action === "reopen"} title={title} description="Thao tác sẽ được ghi nhận trong nhật ký kiểm toán bất biến." confirmLabel="Xác nhận">{needsReason ? <label className="block space-y-1 text-xs font-medium">{action === "lock" ? "Ghi chú phê duyệt" : "Lý do bắt buộc"}<textarea required={needsReason} value={reason} onChange={(event) => { setReason(event.target.value); setValidationError(null); }} className="min-h-24 w-full rounded-md border border-input bg-card px-3 py-2 text-sm" aria-invalid={Boolean(validationError)} /></label> : <p className="text-sm">Đợt {action === "phase-b" ? "sẽ chuyển sang giai đoạn đánh giá" : "sẽ được cập nhật"}.</p>}{validationError ? <Alert className="mt-3" variant="destructive"><AlertDescription>{validationError}</AlertDescription></Alert> : null}{error ? <Alert className="mt-3" variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert> : null}</ConfirmDialog>;
}

function EvidenceDrawer({ open, slot, roundId, onClose, onUploaded }: { open: boolean; slot: SlotCode | null; roundId: string; onClose: () => void; onUploaded: () => void }) {
  const [file, setFile] = React.useState<File | null>(null); const [busy, setBusy] = React.useState(false); const [error, setError] = React.useState<string | null>(null);
  React.useEffect(() => { setFile(null); setError(null); }, [slot, open]);
  const close = () => { if (busy) return; setFile(null); setError(null); onClose(); };
  if (!slot) return null;
  const upload = async () => { if (!file) { setError("Chọn một tệp trước khi tải lên."); return; } const validation = validateEvidenceFile(file); if (validation) { setError(validation); return; } setBusy(true); setError(null); try { await uploadEvidenceFileTwoStep({ ownerModule: "MOD-011", ownerId: roundId, slotCode: slot, file }); onUploaded(); } catch (reason) { setError(errorText(reason)); } finally { setBusy(false); } };
  return <RightDrawer open={open} title="Tải bằng chứng EQA" description={SLOTS.find(([code]) => code === slot)?.[1]} preventClose={busy} onClose={close} footer={<><Button variant="outline" onClick={close}>Hủy</Button><Button onClick={() => void upload()} disabled={busy}>{busy ? "Đang tải…" : "Tải lên & xác nhận"}</Button></>}><label className="block space-y-2 text-sm font-medium">Tệp bằng chứng<input type="file" accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx" onChange={(event) => setFile(event.target.files?.[0] ?? null)} className="block w-full rounded-md border p-2 text-sm" /></label>{file ? <p className="mt-3 text-xs text-muted-foreground">{file.name} · {Math.ceil(file.size / 1024)} KB</p> : null}{error ? <Alert className="mt-3" variant="destructive"><AlertDescription>{error}</AlertDescription></Alert> : null}</RightDrawer>;
}

async function downloadEvidenceZip(round: EqaRound, files: Array<{ id: string; file_name: string; slot_code: string | null; sha256: string }>, setMessage: (message: string) => void) {
  const { zipSync, strToU8 } = await import("fflate");
  const archive: Record<string, Uint8Array> = {}; const manifest: string[] = [`Đợt: ${round.round_code}`, "Lưu ý: Phiếu .docx được tải riêng bằng nút Tải phiếu .docx.", ""];
  for (const file of files) { const link = await apiClient.getFileDownloadUrl(file.id); const response = await fetch(link.download_url); if (!response.ok) throw new Error(`Không thể tải ${file.file_name}.`); archive[`${file.slot_code ?? "khac"}/${file.file_name}`] = new Uint8Array(await response.arrayBuffer()); manifest.push(`${file.slot_code ?? "khac"}/${file.file_name}\t${file.sha256}`); }
  archive["manifest_sha256.txt"] = strToU8(manifest.join("\n")); const blob = new Blob([zipSync(archive)], { type: "application/zip" }); const url = URL.createObjectURL(blob); const anchor = document.createElement("a"); anchor.href = url; anchor.download = `eqa-${round.round_code}-bang-chung.zip`; anchor.click(); URL.revokeObjectURL(url); setMessage("Đã đóng gói bằng chứng và manifest SHA-256.");
}
