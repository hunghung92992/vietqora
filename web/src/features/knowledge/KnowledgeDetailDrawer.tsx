import { lazy, Suspense, useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { UseMutationResult } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { knowledgeApi } from "./api";
import { KnowledgeContent } from "./KnowledgeContent";
import { KnowledgeSpecialty } from "./KnowledgeSpecialty";
import type { KnowledgeItem, PracticeRecord } from "./types";
import { hasQuizQuestions, isSafeMediaUrl, parseHotspots, resolveKnowledgeThumbnailUrl } from "./utils";

const Simulation3dViewer = lazy(() =>
  import("./Simulation3dViewer").then(module => ({ default: module.Simulation3dViewer })),
);

interface Props {
  item: KnowledgeItem | null;
  open: boolean;
  onClose: () => void;
}

export function KnowledgeDetailDrawer({ item, open, onClose }: Props) {
  const client = useQueryClient();
  const [answers, setAnswers] = useState<string[]>([]);
  const [message, setMessage] = useState("");

  useEffect(() => {
    setAnswers([]);
    setMessage("");
  }, [item?.id, open]);

  const detail = useQuery({
    queryKey: ["knowledge-detail", item?.id],
    queryFn: () => knowledgeApi.detail(item?.id ?? ""),
    enabled: open && Boolean(item),
  });
  const submit = useMutation({
    mutationFn: () => knowledgeApi.practice(item?.id ?? "", { answers }),
    onSuccess: async record => {
      setMessage(`Kết quả ${Math.round(record.score_pct)}%`);
      await client.invalidateQueries({ queryKey: ["knowledge-detail", item?.id] });
      await client.invalidateQueries({ queryKey: ["knowledge-summary"] });
    },
    onError: () => setMessage("Chưa thể lưu lượt tự luyện. Vui lòng thử lại."),
  });
  const current = detail.data?.item ?? item;
  const quiz = Array.isArray(current?.content_json.quiz) ? current.content_json.quiz : [];
  const allFiles = detail.data?.evidence_files ?? [];
  const imageFiles = allFiles.filter(
    file => typeof file.preview_url === "string" && isSafeMediaUrl(file.preview_url),
  );
  const nonImageFiles = allFiles.filter(
    file => !(typeof file.preview_url === "string" && isSafeMediaUrl(file.preview_url)),
  );
  const externalThumb =
    imageFiles.length === 0 && current ? resolveKnowledgeThumbnailUrl(current) : null;
  const modelFile = allFiles.find(file => {
    const name = file.file_name.toLowerCase();
    return name.endsWith(".glb") || name.endsWith(".gltf");
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={current?.title ?? "Chi tiết tri thức"}
      description="Không gian đọc và tự luyện CME"
    >
      {detail.isLoading ? (
        <p role="status">Đang tải nội dung…</p>
      ) : current ? (
        <div className="space-y-6">
          <div className="flex flex-wrap gap-2 text-xs text-muted-foreground">
            <span>{current.tenant_id ? "Nội bộ Lab" : "Hệ thống"}</span>
            {current.is_pinned && (
              <span className="rounded-full bg-amber-100 px-2 py-0.5 text-amber-900">Ghim</span>
            )}
          </div>
          {imageFiles.length > 0 ? (
            <section className="space-y-3" aria-label="Hình ảnh minh họa">
              {imageFiles.map(file => (
                <figure key={file.id} className="overflow-hidden rounded-lg border border-border bg-muted/20 p-2">
                  <a href={file.preview_url ?? undefined} target="_blank" rel="noopener noreferrer" className="block">
                    <img
                      src={file.preview_url ?? undefined}
                      alt={file.file_name}
                      className="mx-auto max-h-[55vh] w-auto rounded object-contain"
                    />
                  </a>
                  <figcaption className="mt-2 flex items-center justify-between gap-2 px-1 text-xs text-muted-foreground">
                    <span className="truncate">{file.file_name}</span>
                    <FileLink fileId={file.id} name="Tải xuống" />
                  </figcaption>
                </figure>
              ))}
            </section>
          ) : externalThumb ? (
            <div className="overflow-hidden rounded-lg border border-border bg-muted/20 p-2">
              <img
                src={externalThumb}
                alt={current.title}
                className="mx-auto max-h-[55vh] w-auto rounded object-contain"
              />
            </div>
          ) : null}
          <KnowledgeContent content={current.content_json} />
          <KnowledgeSpecialty moduleCode={current.module_code} item={current} />
          {current.module_code === "MOD-007" && (
            <Suspense fallback={<p role="status">Đang tải trình xem mô phỏng…</p>}>
              <Simulation3dViewer
                source={String(current.content_json.media_url ?? "")}
                type={String(current.content_json.media_type ?? "")}
                glbFileId={modelFile?.id}
                hotspots={parseHotspots(current.content_json.hotspots)}
              />
            </Suspense>
          )}
          {nonImageFiles.length > 0 ? (
            <section>
              <h3 className="mb-2 text-sm font-semibold">Tệp đính kèm</h3>
              <ul className="space-y-2">
                {nonImageFiles.map(file => (
                  <li key={file.id}><FileLink fileId={file.id} name={file.file_name} /></li>
                ))}
              </ul>
            </section>
          ) : null}
          {hasQuizQuestions(current.content_json) && (
            <QuizSection
              quiz={quiz}
              status={current.status}
              answers={answers}
              setAnswers={setAnswers}
              submit={submit}
              message={message}
              history={detail.data?.recent_practice ?? []}
            />
          )}
        </div>
      ) : (
        <p role="alert">Không tải được nội dung tri thức.</p>
      )}
    </RightDrawer>
  );
}

function QuizSection({ quiz, status, answers, setAnswers, submit, message, history }: {
  quiz: unknown[];
  status: KnowledgeItem["status"];
  answers: string[];
  setAnswers: React.Dispatch<React.SetStateAction<string[]>>;
  submit: UseMutationResult<
    PracticeRecord & { module_code: KnowledgeItem["module_code"]; item_id: string },
    Error,
    void,
    unknown
  >;
  message: string;
  history: PracticeRecord[];
}) {
  if (status === "DRAFT" || status === "ARCHIVED") {
    return <p className="text-sm text-muted-foreground">
      Chỉ tự luyện CME khi bài viết đã xuất bản.
    </p>;
  }
  if (status !== "PUBLISHED") return null;

  return (
    <section className="rounded-lg border border-border p-4">
      <h3 className="mb-3 text-sm font-semibold">Tự luyện CME</h3>
      <div className="space-y-4">
        {quiz.map((entry, index) => (
          <QuizQuestion
            key={index}
            value={entry}
            index={index}
            selected={answers[index] ?? ""}
            onChange={value => setAnswers(previous => {
              const next = [...previous];
              next[index] = value;
              return next;
            })}
          />
        ))}
      </div>
      <Button
        className="mt-4"
        disabled={submit.isPending || answers.length !== quiz.length || answers.some(value => !value)}
        onClick={() => submit.mutate()}
      >
        {submit.isPending ? "Đang chấm…" : "Nộp bài"}
      </Button>
      {message && <p className="mt-2 text-sm" role="status">{message}</p>}
      <PracticeHistory rows={history} />
    </section>
  );
}

function QuizQuestion({ value, index, selected, onChange }: {
  value: unknown;
  index: number;
  selected: string;
  onChange: (value: string) => void;
}) {
  if (!value || typeof value !== "object") return null;
  const question = "question" in value && typeof value.question === "string"
    ? value.question
    : `Câu hỏi ${index + 1}`;
  const options = "options" in value && Array.isArray(value.options)
    ? value.options.filter((option): option is string => typeof option === "string")
    : [];

  return (
    <fieldset>
      <legend className="mb-2 text-sm">{question}</legend>
      <div className="grid gap-2">
        {options.map(option => (
          <label key={option} className="flex min-h-10 items-center gap-2 rounded-md border border-border px-3 text-sm">
            <input type="radio" name={`quiz-${index}`} value={option}
              checked={selected === option} onChange={() => onChange(option)}
            />
            {option}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

function PracticeHistory({ rows }: { rows: PracticeRecord[] }) {
  if (!rows.length) return <p className="mt-3 text-xs text-muted-foreground">Chưa có lượt tự luyện.</p>;
  return (
    <ol className="mt-4 space-y-1 border-t border-border pt-3 text-xs text-muted-foreground">
      {rows.slice(0, 10).map(row => (
        <li key={row.id} className="flex justify-between gap-2">
          <time dateTime={row.completed_at}>
            {new Date(row.completed_at).toLocaleString("vi-VN")}
          </time>
          <strong>{Math.round(row.score_pct)}%</strong>
        </li>
      ))}
    </ol>
  );
}

function FileLink({ fileId, name }: { fileId: string; name: string }) {
  const [href, setHref] = useState<string | null>(null);
  const [error, setError] = useState(false);
  const openFile = async () => {
    try {
      const url = await knowledgeApi.fileUrl(fileId);
      if (isSafeMediaUrl(url)) {
        setHref(new URL(url).href);
      } else {
        setError(true);
      }
    } catch {
      setError(true);
    }
  };

  return href ? (
    <a className="text-primary underline" href={href} target="_blank" rel="noopener noreferrer">
      {name}
    </a>
  ) : (
    <Button variant="link" className="h-auto p-0" onClick={() => void openFile()}>
      {error ? "Không tải được tệp" : name}
    </Button>
  );
}
