import * as React from "react";
import { useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { validationApi } from "../api";
import { getProtocolGuide } from "../protocolGuides";
import type {
  UpdateValidationGuidePayload,
  ValidationProtocolGuideDto,
  ValidationGuideVideoSource,
} from "../guideTypes";
import { formatValidationError } from "../utils";
import { GuideTextListEditor } from "./GuideTextListEditor";
import { uploadValidationGuideVideo, validateGuideVideoFile } from "../uploadValidationGuideVideo";
import { resolveVideoUrl } from "../videoUrl";

export interface ValidationGuideEditorDrawerProps {
  open: boolean;
  protocolCode: string;
  guide?: ValidationProtocolGuideDto;
  onClose: () => void;
  onSaved: () => void;
}

function initialPayload(guide: ValidationProtocolGuideDto | undefined, code: string): UpdateValidationGuidePayload {
  const defaults = getProtocolGuide(code);
  return {
    section_ref: guide?.section_ref ?? defaults.sectionRef,
    sample_prep_title: guide?.sample_prep_title ?? defaults.samplePrepTitle,
    principles: [...(guide?.principles ?? defaults.principles)],
    records_to_keep: [...(guide?.records_to_keep ?? defaults.recordsToKeep)],
    video_title: guide?.video_title ?? defaults.videoTitle,
    video_duration_hint: guide?.video_duration_hint ?? defaults.videoDurationHint,
    video_source_type: guide?.video_source_type ?? "NONE",
    video_url: guide?.video_url ?? null,
    video_file_id: guide?.video_file_id ?? null,
  };
}

export function ValidationGuideEditorDrawer({
  open,
  protocolCode,
  guide,
  onClose,
  onSaved,
}: ValidationGuideEditorDrawerProps) {
  const queryClient = useQueryClient();
  const [form, setForm] = React.useState(() => initialPayload(guide, protocolCode));
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const [status, setStatus] = React.useState<string | null>(null);
  const [uploadName, setUploadName] = React.useState(guide?.video_file_name ?? "");
  const [resetConfirm, setResetConfirm] = React.useState(false);
  const [hasOverride, setHasOverride] = React.useState(Boolean(guide));

  const update = <K extends keyof UpdateValidationGuidePayload>(key: K, value: UpdateValidationGuidePayload[K]) => {
    setForm((previous) => ({ ...previous, [key]: value }));
  };

  const save = async () => {
    if (form.video_source_type === "UPLOAD" && !form.video_file_id) {
      setError("Hãy tải video lên trước khi lưu chế độ UPLOAD.");
      return;
    }
    if (form.video_source_type === "URL" && resolveVideoUrl(form.video_url ?? "").kind === "invalid") {
      setError("Liên kết video phải là URL HTTPS hợp lệ, không chứa thông tin đăng nhập hoặc địa chỉ nội bộ.");
      return;
    }
    setBusy(true);
    setError(null);
    setStatus(null);
    try {
      await validationApi.upsertGuide(protocolCode, form);
      await queryClient.invalidateQueries({ queryKey: ["validation", "guides"] });
      setStatus("Đã lưu hướng dẫn và video cho chuẩn này.");
      onSaved();
      onClose();
    } catch (saveError) {
      setError(formatValidationError(saveError));
    } finally {
      setBusy(false);
    }
  };

  const upload = async (file: File | undefined) => {
    if (!file) return;
    const validationError = validateGuideVideoFile(file);
    if (validationError) {
      setError(validationError);
      return;
    }
    setBusy(true);
    setError(null);
    setStatus("Đang chuẩn bị tải video…");
    try {
      const ensured = await validationApi.ensureGuide(protocolCode);
      setHasOverride(true);
      const result = await uploadValidationGuideVideo(ensured.id, file);
      const uploadedForm: UpdateValidationGuidePayload = {
        ...form,
        video_file_id: result.file_id,
        video_source_type: "UPLOAD",
        video_url: null,
      };
      await validationApi.upsertGuide(protocolCode, uploadedForm);
      setForm(uploadedForm);
      setHasOverride(true);
      setUploadName(result.file_name);
      await queryClient.invalidateQueries({ queryKey: ["validation", "guides"] });
      setStatus("Video đã tải lên, xác nhận SHA-256 và lưu vào hướng dẫn.");
      onSaved();
    } catch (uploadError) {
      setError(formatValidationError(uploadError));
      setStatus(null);
    } finally {
      setBusy(false);
    }
  };

  const reset = async () => {
    setBusy(true);
    setError(null);
    try {
      await validationApi.resetGuide(protocolCode);
      await queryClient.invalidateQueries({ queryKey: ["validation", "guides"] });
      setResetConfirm(false);
      onSaved();
      onClose();
    } catch (resetError) {
      setError(formatValidationError(resetError));
    } finally {
      setBusy(false);
    }
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      preventClose={busy}
      title="Biên tập hướng dẫn & video"
      description={"Cấu hình nội dung cho " + getProtocolGuide(protocolCode).shortLabel + "."}
      footer={
        <div className="flex w-full flex-wrap items-center justify-between gap-2">
          <div>
            {hasOverride ? (
              <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => setResetConfirm(true)}>
                Khôi phục mặc định hệ thống
              </Button>
            ) : null}
          </div>
          <div className="flex gap-2">
            <Button type="button" size="sm" variant="outline" disabled={busy} onClick={onClose}>Hủy</Button>
            <Button type="button" size="sm" disabled={busy} onClick={() => void save()}>
              {busy ? "Đang xử lý…" : "Lưu hướng dẫn"}
            </Button>
          </div>
        </div>
      }
    >
      <div className="space-y-5">
        {error ? <Alert variant="destructive" role="alert"><AlertDescription>{error}</AlertDescription></Alert> : null}
        {status ? <Alert role="status"><AlertDescription>{status}</AlertDescription></Alert> : null}
        <fieldset disabled={busy} className="space-y-5 disabled:opacity-70">
        <section className="space-y-3" aria-labelledby="guide-editor-sample-title">
          <h3 id="guide-editor-sample-title" className="border-l-2 border-primary pl-2.5 text-sm font-semibold">Hướng dẫn Chuẩn bị Mẫu</h3>
          <div className="grid gap-3 sm:grid-cols-2">
            <label className="space-y-1 text-xs font-medium">Mục tham chiếu (section_ref)<Input aria-label="Mục tham chiếu section_ref" maxLength={160} value={form.section_ref} onChange={(event) => update("section_ref", event.target.value)} /></label>
            <label className="space-y-1 text-xs font-medium">Tiêu đề nguyên tắc (sample_prep_title)<Input aria-label="Tiêu đề nguyên tắc sample_prep_title" maxLength={200} value={form.sample_prep_title} onChange={(event) => update("sample_prep_title", event.target.value)} /></label>
          </div>
          <GuideTextListEditor label="Nguyên tắc chung" values={form.principles} onChange={(values) => update("principles", values)} />
          <GuideTextListEditor label="Hồ sơ cần lưu trữ" values={form.records_to_keep} onChange={(values) => update("records_to_keep", values)} />
        </section>

        <section className="space-y-3 border-t border-border pt-4" aria-labelledby="guide-editor-video-title">
          <h3 id="guide-editor-video-title" className="border-l-2 border-primary pl-2.5 text-sm font-semibold">Video hướng dẫn</h3>
          <div className="grid gap-3 sm:grid-cols-2">
            <label className="space-y-1 text-xs font-medium">Tiêu đề video<Input aria-label="Tiêu đề video" maxLength={200} value={form.video_title} onChange={(event) => update("video_title", event.target.value)} /></label>
            <label className="space-y-1 text-xs font-medium">Thời lượng gợi ý<Input aria-label="Thời lượng gợi ý" maxLength={32} value={form.video_duration_hint} onChange={(event) => update("video_duration_hint", event.target.value)} /></label>
          </div>
          <fieldset className="grid gap-2 sm:grid-cols-3">
            <legend className="mb-2 text-xs font-semibold">Nguồn video</legend>
            {([
              ["NONE", "Chưa gắn video"],
              ["URL", "Gắn liên kết HTTPS"],
              ["UPLOAD", "Tải tệp video .mp4 / .webm ≤ 50 MB"],
            ] as const).map(([value, label]) => (
              <label key={value} className="flex min-h-11 items-start gap-2 rounded-md border border-border p-2 text-xs">
                <input type="radio" name="guide-video-source" checked={form.video_source_type === value} onChange={() => update("video_source_type", value as ValidationGuideVideoSource)} />
                <span>{label}</span>
              </label>
            ))}
          </fieldset>
          {form.video_source_type === "URL" ? (
            <label className="block space-y-1 text-xs font-medium">Liên kết video HTTPS
              <Input type="url" inputMode="url" value={form.video_url ?? ""} onChange={(event) => update("video_url", event.target.value || null)} placeholder="https://…" />
              <span className="block font-normal text-muted-foreground">Video nhúng chỉ hỗ trợ YouTube, Vimeo và Google Drive. Liên kết HTTPS khác sẽ mở ở tab mới.</span>
            </label>
          ) : null}
          {form.video_source_type === "UPLOAD" ? (
            <div className="space-y-2">
              <label className="block space-y-1 text-xs font-medium">Chọn video (MP4/WebM, tối đa 50 MB)
              <input type="file" accept=".mp4,.webm,video/mp4,video/webm" disabled={busy} onChange={(event) => { void upload(event.target.files?.[0]); event.currentTarget.value = ""; }} className="block w-full rounded-md border border-input bg-background p-2 text-xs" />
              </label>
              {uploadName ? <p className="break-all text-xs text-emerald-700" role="status">Đã sẵn sàng: {uploadName}</p> : null}
            </div>
          ) : null}
        </section>
        </fieldset>
      </div>
      <ConfirmDialog
        open={resetConfirm}
        onClose={() => setResetConfirm(false)}
        onConfirm={reset}
        title="Khôi phục mặc định hệ thống?"
        description="Bản tùy chỉnh của Lab cho chuẩn này sẽ bị xóa và nội dung mặc định được dùng lại."
        confirmLabel="Xác nhận khôi phục"
        cancelLabel="Giữ nội dung"
        destructive
        busy={busy}
      />
    </RightDrawer>
  );
}
