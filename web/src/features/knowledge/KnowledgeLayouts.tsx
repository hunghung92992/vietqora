import { useState, type KeyboardEvent } from "react";
import { Microscope, Pencil } from "lucide-react";
import { Button } from "@/components/ui/button";
import { canEditItem } from "./permissions";
import { useAuth } from "@/contexts/auth-context";
import type { KnowledgeItem, ModuleCode } from "./types";
import { normalizeVietnamese, resolveKnowledgeThumbnailUrl } from "./utils";

type Me = ReturnType<typeof useAuth>["me"];

interface LayoutProps {
  moduleCode: ModuleCode;
  items: KnowledgeItem[];
  me: Me;
  onOpen: (item: KnowledgeItem) => void;
  onEdit: (item: KnowledgeItem) => void;
}

function str(value: unknown): string {
  return typeof value === "string" ? value.trim() : "";
}

function formatShortDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return new Intl.DateTimeFormat("vi-VN", { day: "2-digit", month: "2-digit", year: "numeric" }).format(date);
}

function ThumbnailImage({ src, alt, fallback }: { src: string | null; alt: string; fallback?: boolean }) {
  const [failed, setFailed] = useState(false);
  if (!src || failed) {
    return fallback ? <Microscope className="size-10 text-muted-foreground/50" aria-hidden="true" /> : null;
  }
  return <img src={src} alt={alt} className="h-full w-full object-cover" loading="lazy" onError={() => setFailed(true)} />;
}

function EditBtn({ show, onEdit }: { show: boolean; onEdit: () => void }) {
  if (!show) return null;
  return (
    <Button
      type="button"
      size="sm"
      variant="ghost"
      className="h-7 px-2 text-xs text-muted-foreground"
      onClick={(event) => { event.stopPropagation(); onEdit(); }}
    >
      <Pencil className="mr-1 size-3" aria-hidden="true" /> Sửa
    </Button>
  );
}

function openOnKey(event: KeyboardEvent, action: () => void): void {
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    action();
  }
}

function validityBadgeClass(status: string): string {
  const norm = normalizeVietnamese(status);
  if (norm.includes("mot phan")) return "bg-amber-50 text-amber-800 border-amber-200";
  if (norm.includes("het hieu luc")) return "bg-red-50 text-red-700 border-red-200";
  if (norm.includes("chua co")) return "bg-slate-100 text-slate-700 border-slate-200";
  return "bg-emerald-50 text-emerald-700 border-emerald-200";
}

function SlidesGrid({ items, me, onOpen, onEdit }: Omit<LayoutProps, "moduleCode">) {
  return (
    <section className="grid min-w-0 gap-4 sm:grid-cols-2 lg:grid-cols-4">
      {items.map((item) => {
        const thumb = resolveKnowledgeThumbnailUrl(item);
        const meta = [str(item.content_json.specialty), str(item.content_json.specimen_type)].filter(Boolean).join(" · ");
        return (
          <article
            key={item.id}
            onClick={() => onOpen(item)}
            onKeyDown={(e) => openOnKey(e, () => onOpen(item))}
            tabIndex={0}
            role="button"
            className="group flex cursor-pointer flex-col overflow-hidden rounded-lg border border-border bg-card transition-colors hover:border-primary/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            <div className="flex aspect-square w-full items-center justify-center bg-muted/40">
              <ThumbnailImage key={thumb ?? "empty"} src={thumb} alt={item.title} fallback />
            </div>
            <div className="flex flex-1 flex-col p-3.5">
              <div className="flex items-start justify-between gap-2">
                <h2 className="line-clamp-2 text-sm font-semibold text-primary group-hover:underline">{item.title}</h2>
                <EditBtn show={canEditItem(me, item)} onEdit={() => onEdit(item)} />
              </div>
              <p className="mt-1.5 text-xs text-muted-foreground">{meta || "Tiêu bản tham khảo"}</p>
            </div>
          </article>
        );
      })}
    </section>
  );
}

function CompactTextGrid({
  items,
  me,
  onOpen,
  onEdit,
  fallbackMeta,
}: Omit<LayoutProps, "moduleCode"> & { fallbackMeta: (c: Record<string, unknown>) => string }) {
  return (
    <section className="grid min-w-0 gap-3 sm:grid-cols-2 lg:grid-cols-4">
      {items.map((item) => (
        <article
          key={item.id}
          onClick={() => onOpen(item)}
          onKeyDown={(e) => openOnKey(e, () => onOpen(item))}
          tabIndex={0}
          role="button"
          className="group flex cursor-pointer flex-col justify-between rounded-lg border border-border bg-card p-4 transition-colors hover:border-primary/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <div>
            <div className="flex items-start justify-between gap-2">
              <h2 className="line-clamp-2 text-sm font-semibold text-primary group-hover:underline">{item.title}</h2>
              <EditBtn show={canEditItem(me, item)} onEdit={() => onEdit(item)} />
            </div>
            <p className="mt-1.5 line-clamp-2 text-xs leading-relaxed text-muted-foreground">
              {fallbackMeta(item.content_json)}
            </p>
          </div>
        </article>
      ))}
    </section>
  );
}

function RegulationsList({ items, me, onOpen, onEdit }: Omit<LayoutProps, "moduleCode">) {
  return (
    <section className="rounded-lg border border-border bg-card">
      <div className="flex items-center justify-between border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <span className="h-4 w-1 rounded-full bg-primary" aria-hidden="true" />
          <h2 className="text-sm font-semibold">Danh sách văn bản</h2>
        </div>
        <span className="text-xs text-muted-foreground">Mới ban hành trước</span>
      </div>
      <ul className="divide-y divide-border">
        {items.map((item) => {
          const c = item.content_json;
          const docNo = str(c.document_number);
          const issuer = str(c.issuer);
          const issued = formatShortDate(str(c.issued_at) || item.published_at);
          const validity = str(c.effective_status) || "Còn hiệu lực";
          const summary = str(c.summary) || str(c.body);
          return (
            <li
              key={item.id}
              onClick={() => onOpen(item)}
              onKeyDown={(e) => openOnKey(e, () => onOpen(item))}
              tabIndex={0}
              role="button"
              className="group cursor-pointer px-4 py-3.5 transition-colors hover:bg-muted/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <div className="flex items-start justify-between gap-3">
                <h3 className="text-sm font-semibold text-primary group-hover:underline">{item.title}</h3>
                <EditBtn show={canEditItem(me, item)} onEdit={() => onEdit(item)} />
              </div>
              <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
                {docNo ? <strong className="text-foreground">{docNo}</strong> : null}
                {issuer ? <span>· {issuer}</span> : null}
                {issued ? <span>· ban hành {issued}</span> : null}
                <span className={`inline-flex rounded-full border px-2 py-0.5 text-[11px] font-medium ${validityBadgeClass(validity)}`}>
                  {validity}
                </span>
              </div>
              {summary ? <p className="mt-1.5 line-clamp-2 text-xs leading-relaxed text-muted-foreground">{summary}</p> : null}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function NewsSplitView({ items, me, onOpen, onEdit }: Omit<LayoutProps, "moduleCode">) {
  const events = items.filter((item) => {
    const cat = normalizeVietnamese(`${str(item.content_json.category)} ${str(item.content_json.type)}`);
    return cat.includes("su kien") || cat.includes("event") || Boolean(str(item.content_json.event_date));
  });
  const eventIds = new Set(events.map((item) => item.id));
  const news = items.filter((item) => !eventIds.has(item.id));
  const renderCard = (heading: string, list: KnowledgeItem[], emptyText: string) => (
    <section className="rounded-lg border border-border bg-card">
      <div className="flex items-center gap-2 border-b border-border px-4 py-3">
        <span className="h-4 w-1 rounded-full bg-primary" aria-hidden="true" />
        <h2 className="text-sm font-semibold">{heading}</h2>
      </div>
      {list.length === 0 ? (
        <p className="px-4 py-8 text-sm text-muted-foreground">{emptyText}</p>
      ) : (
        <ul className="divide-y divide-border">
          {list.map((item) => (
            <li
              key={item.id}
              onClick={() => onOpen(item)}
              onKeyDown={(e) => openOnKey(e, () => onOpen(item))}
              tabIndex={0}
              role="button"
              className="group cursor-pointer px-4 py-3 transition-colors hover:bg-muted/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              <div className="flex items-start justify-between gap-2">
                <h3 className="text-sm font-semibold text-primary group-hover:underline">{item.title}</h3>
                <EditBtn show={canEditItem(me, item)} onEdit={() => onEdit(item)} />
              </div>
              <p className="mt-1 text-xs text-muted-foreground">
                {formatShortDate(str(item.content_json.event_date) || item.published_at || item.updated_at)}
              </p>
              {str(item.content_json.summary) ? (
                <p className="mt-1 line-clamp-2 text-xs text-muted-foreground">{str(item.content_json.summary)}</p>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
  return (
    <div className="grid gap-4 md:grid-cols-2">
      {renderCard("Sự kiện sắp tới", events, "Chưa có sự kiện sắp tới.")}
      {renderCard("Tin mới", news, "Chưa có tin nào.")}
    </div>
  );
}

function ArticlesGrid({ items, me, onOpen, onEdit }: Omit<LayoutProps, "moduleCode">) {
  return (
    <section className="grid min-w-0 gap-4 sm:grid-cols-2 lg:grid-cols-3">
      {items.map((item) => {
        const c = item.content_json;
        const thumb = resolveKnowledgeThumbnailUrl(item);
        const date = formatShortDate(item.published_at || item.updated_at);
        const cat = str(c.category);
        const readMins = typeof c.read_minutes === "number" ? `${c.read_minutes} phút đọc` : "";
        const meta = [date, cat, readMins].filter(Boolean).join(" · ");
        const excerpt = str(c.summary) || str(c.body);
        return (
          <article
            key={item.id}
            onClick={() => onOpen(item)}
            onKeyDown={(e) => openOnKey(e, () => onOpen(item))}
            tabIndex={0}
            role="button"
            className="group flex cursor-pointer flex-col overflow-hidden rounded-lg border border-border bg-card transition-colors hover:border-primary/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            {thumb ? (
              <div className="aspect-video w-full bg-muted/40">
                <ThumbnailImage key={thumb} src={thumb} alt={item.title} />
              </div>
            ) : null}
            <div className="flex flex-1 flex-col p-4">
              <div className="flex items-start justify-between gap-2">
                <h2 className="line-clamp-2 text-base font-semibold text-primary group-hover:underline">{item.title}</h2>
                <EditBtn show={canEditItem(me, item)} onEdit={() => onEdit(item)} />
              </div>
              {meta ? <p className="mt-1.5 text-xs text-muted-foreground">{meta}</p> : null}
              {excerpt ? <p className="mt-2 line-clamp-3 text-xs leading-relaxed text-muted-foreground">{excerpt}</p> : null}
            </div>
          </article>
        );
      })}
    </section>
  );
}

export function KnowledgeModuleResults({ moduleCode, items, me, onOpen, onEdit }: LayoutProps) {
  if (moduleCode === "MOD-009") return <NewsSplitView items={items} me={me} onOpen={onOpen} onEdit={onEdit} />;
  if (!items.length) {
    return (
      <p className="rounded-lg border border-dashed border-border py-12 text-center text-sm text-muted-foreground">
        Chưa có nội dung phù hợp với bộ lọc.
      </p>
    );
  }
  if (moduleCode === "MOD-005") return <SlidesGrid items={items} me={me} onOpen={onOpen} onEdit={onEdit} />;
  if (moduleCode === "MOD-006") {
    return <CompactTextGrid items={items} me={me} onOpen={onOpen} onEdit={onEdit} fallbackMeta={(c) => [str(c.specialty), str(c.specimen_type) || str(c.reference_range)].filter(Boolean).join(" · ") || "Xét nghiệm tham khảo"} />;
  }
  if (moduleCode === "MOD-007") {
    return <CompactTextGrid items={items} me={me} onOpen={onOpen} onEdit={onEdit} fallbackMeta={(c) => str(c.method) || str(c.summary) || "Mô phỏng quy trình & nguyên lý xét nghiệm"} />;
  }
  if (moduleCode === "MOD-008") return <RegulationsList items={items} me={me} onOpen={onOpen} onEdit={onEdit} />;
  return <ArticlesGrid items={items} me={me} onOpen={onOpen} onEdit={onEdit} />;
}
