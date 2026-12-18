import { useEffect, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ApiError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { RightDrawer } from "@/components/ui/right-drawer";
import { knowledgeApi } from "./api";
import { MODULES } from "./moduleConfig";
import { SpecialtyFields } from "./SpecialtyFields";
import type { KnowledgeItem, ModuleCode } from "./types";

interface Props {
  moduleCode: ModuleCode;
  item: KnowledgeItem | null;
  open: boolean;
  onClose: () => void;
  globalAllowed: boolean;
}

export function KnowledgeStudioDrawer({
  moduleCode, item, open, onClose, globalAllowed,
}: Props) {
  const config = MODULES[moduleCode];
  const client = useQueryClient();
  const [title, setTitle] = useState("");
  const [summary, setSummary] = useState("");
  const [body, setBody] = useState("");
  const [specialtyFields, setSpecialtyFields] = useState<Record<string, string>>({});
  const [quizText, setQuizText] = useState("[]");
  const [scope, setScope] = useState<"LAB" | "GLOBAL">("LAB");
  const [pinned, setPinned] = useState(false);
  const [ack, setAck] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    const content = item?.content_json ?? {};
    const fields = Object.entries(content).filter(([key, value]) =>
      key !== "summary" && key !== "body" && typeof value === "string",
    ) as [string, string][];
    setTitle(item?.title ?? "");
    setSummary(typeof content.summary === "string" ? content.summary : "");
    setBody(typeof content.body === "string" ? content.body : "");
    setSpecialtyFields(Object.fromEntries(fields));
    setQuizText(JSON.stringify(content.quiz ?? [], null, 2));
    setScope(item?.tenant_id === null ? "GLOBAL" : "LAB");
    setPinned(item?.is_pinned ?? false);
    setAck(item?.require_ack ?? false);
    setError("");
  }, [item, open]);

  const save = useMutation({
    mutationFn: async () => {
      let quiz: unknown;
      try {
        quiz = JSON.parse(quizText) as unknown;
      } catch {
        throw new Error("Câu hỏi CME cần đúng định dạng JSON.");
      }
      const content_json = {
        ...config.contentTemplate,
        ...(item?.content_json ?? {}),
        summary,
        body,
        quiz,
        ...specialtyFields,
      };
      const slug = item?.slug ?? title.normalize("NFD")
        .replace(/[đĐ]/g, "d")
        .replace(/[\u0300-\u036f]/g, "")
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "");
      const payload = { title, slug, content_json, is_pinned: pinned, require_ack: ack };
      return item
        ? knowledgeApi.update(item.id, payload)
        : knowledgeApi.create({ module_code: moduleCode, scope, ...payload });
    },
    onSuccess: async () => {
      setError("");
      await client.invalidateQueries({ queryKey: ["knowledge-items", moduleCode] });
      onClose();
    },
    onError: (cause: unknown) => {
      const message = cause instanceof ApiError && cause.status === 422
        ? `Nội dung chưa qua kiểm tra Zero-PII hoặc định dạng an toàn. ${cause.detail}`
        : cause instanceof Error ? cause.message : "Không thể lưu nội dung.";
      setError(message);
    },
  });

  const transition = useMutation({
    mutationFn: (action: "publish" | "archive") => action === "publish"
      ? knowledgeApi.publish(item?.id ?? "")
      : knowledgeApi.archive(item?.id ?? ""),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: ["knowledge-items", moduleCode] });
      onClose();
    },
    onError: () => setError("Không thể cập nhật trạng thái nội dung."),
  });

  const upload = useMutation({
    mutationFn: (file: File) => knowledgeApi.presign(file, item?.id ?? "", moduleCode),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: ["knowledge-detail", item?.id] });
    },
    onError: () => setError("Không thể tải tệp lên. Kiểm tra loại tệp, quyền và trạng thái Lab."),
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={item ? "Sửa nội dung" : "Tạo nội dung"}
      description={config.title}
      preventClose={save.isPending}
    >
      <form
        className="space-y-4"
        onSubmit={event => { event.preventDefault(); save.mutate(); }}
      >
        <label className="block space-y-1 text-sm">
          <span>Tiêu đề</span>
          <Input value={title} required maxLength={300}
            onChange={event => setTitle(event.target.value)}
          />
        </label>
        {!item && globalAllowed && (
          <label className="block space-y-1 text-sm">
            <span>Phạm vi</span>
            <select className="h-9 w-full rounded-md border border-border bg-card px-3"
              value={scope}
              onChange={event => setScope(event.target.value as "LAB" | "GLOBAL")}
            >
              <option value="LAB">Nội bộ Lab</option>
              <option value="GLOBAL">Hệ thống</option>
            </select>
          </label>
        )}
        <label className="block space-y-1 text-sm">
          <span>Tóm tắt</span>
          <Textarea rows={2} value={summary}
            onChange={event => setSummary(event.target.value)}
          />
        </label>
        <SpecialtyFields moduleCode={moduleCode} values={specialtyFields}
          onChange={setSpecialtyFields}
        />
        <label className="block space-y-1 text-sm">
          <span>Nội dung</span>
          <Textarea rows={8} value={body} onChange={event => setBody(event.target.value)} />
        </label>
        <label className="block space-y-1 text-sm">
          <span>Câu hỏi tự luyện CME (JSON)</span>
          <Textarea rows={6} value={quizText} onChange={event => setQuizText(event.target.value)} />
          <span className="text-xs text-muted-foreground">
            Mỗi câu cần question, options và answer.
          </span>
        </label>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={pinned}
            onChange={event => setPinned(event.target.checked)}
          /> Ghim nội dung
        </label>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={ack}
            onChange={event => setAck(event.target.checked)}
          /> Yêu cầu xác nhận đã đọc
        </label>
        {item && (
          <label className="block space-y-1 text-sm">
            <span>Tệp đính kèm</span>
            <Input type="file"
              accept={moduleCode === "MOD-007"
                ? "image/*,application/pdf,model/gltf-binary,.glb,video/mp4"
                : "image/*,application/pdf"}
              onChange={event => {
                const file = event.target.files?.[0];
                if (file) upload.mutate(file);
              }}
            />
          </label>
        )}
        {error && (
          <p role="alert" className="rounded-md border border-red-200 bg-red-50 p-3 text-sm text-red-800">
            {error}
          </p>
        )}
        <div className="flex flex-wrap gap-2">
          <Button type="submit" disabled={save.isPending}>
            {save.isPending ? "Đang lưu…" : item ? "Lưu thay đổi" : "Lưu bản nháp"}
          </Button>
          {item?.status === "DRAFT" && (
            <Button type="button" variant="secondary" disabled={transition.isPending}
              onClick={() => transition.mutate("publish")}
            >Xuất bản</Button>
          )}
          {item?.status === "PUBLISHED" && (
            <Button type="button" variant="outline" disabled={transition.isPending}
              onClick={() => transition.mutate("archive")}
            >Lưu trữ</Button>
          )}
        </div>
      </form>
    </RightDrawer>
  );
}
