import { Button } from "@/components/ui/button";
import type { KnowledgeItem } from "./types";
import { hasQuizQuestions } from "./utils";

interface Props {
  item: KnowledgeItem;
  editable: boolean;
  canPractice: boolean;
  onOpen: () => void;
  onEdit: () => void;
}

export function KnowledgeCard({ item, editable, canPractice, onOpen, onEdit }: Props) {
  return (
    <article className="flex min-w-0 flex-col rounded-lg border border-border bg-card p-4
      transition-colors hover:border-primary/40">
      <div className="mb-2 flex items-center gap-2 text-xs text-muted-foreground">
        <span>{item.tenant_id ? "Nội bộ Lab" : "Hệ thống"}</span>
        {item.is_pinned && (
          <span className="inline-flex items-center gap-1 rounded-full bg-amber-100 px-2 py-0.5
            text-amber-900">Ghim</span>
        )}
      </div>
      <h2 className="line-clamp-2 text-base font-semibold">{item.title}</h2>
      <p className="mt-2 line-clamp-3 flex-1 text-sm leading-5 text-muted-foreground">
        {String(item.content_json.summary ?? item.content_json.body
          ?? "Mở nội dung để xem chi tiết và tài liệu đi kèm.")}
      </p>
      <div className="mt-4 flex flex-wrap justify-between gap-2 border-t border-border pt-3">
        <Button variant="outline" size="sm" onClick={onOpen}>
          Đọc{canPractice && hasQuizQuestions(item.content_json)
            ? " & tự luyện"
            : " chi tiết"}
        </Button>
        {editable && <Button size="sm" variant="ghost" onClick={onEdit}>Sửa</Button>}
      </div>
    </article>
  );
}
