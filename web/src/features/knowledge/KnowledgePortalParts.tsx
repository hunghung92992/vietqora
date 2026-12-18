import { Input } from "@/components/ui/input";
import { canEditItem, canPractice } from "./permissions";
import { useAuth } from "@/contexts/auth-context";
import { KnowledgeCard } from "./KnowledgeCard";
import type { KnowledgeItem, KnowledgeScope, KnowledgeStatus } from "./types";

export function KnowledgeFilters({ search, setSearch, scope, setScope, category, setCategory,
  status, setStatus, filters, editable }: {
  search: string;
  setSearch: (value: string) => void;
  scope: KnowledgeScope;
  setScope: (value: KnowledgeScope) => void;
  category: string;
  setCategory: (value: string) => void;
  status: KnowledgeStatus;
  setStatus: (value: KnowledgeStatus) => void;
  filters: string[];
  editable: boolean;
}) {
  const scopes: Array<[KnowledgeScope, string]> = [
    ["ALL", "Tất cả"], ["GLOBAL", "Hệ thống"], ["LAB", "Nội bộ Lab"],
  ];
  const statuses: Array<[KnowledgeStatus, string]> = [
    ["PUBLISHED", "Đã xuất bản"], ["DRAFT", "Bản nháp"], ["ARCHIVED", "Lưu trữ"],
  ];
  return (
    <section className="space-y-3 rounded-lg border border-border bg-card p-3 sm:p-4"
      aria-label="Bộ lọc thư viện">
      <label className="relative block">
        <span className="absolute left-3 top-1.5 text-muted-foreground" aria-hidden="true">⌕</span>
        <Input className="pl-9" value={search} onChange={event => setSearch(event.target.value)}
          placeholder="Tìm kiếm nội dung" aria-label="Tìm kiếm nội dung"
        />
      </label>
      <div className="flex flex-wrap items-center gap-2">
        <div className="flex rounded-md bg-secondary p-1" aria-label="Phạm vi nội dung">
          {scopes.map(([value, label]) => (
            <button key={value} type="button" aria-pressed={scope === value}
              className={`rounded px-3 py-1.5 text-xs ${scope === value
                ? "bg-white text-primary shadow-sm" : "text-muted-foreground"}`}
              onClick={() => setScope(value)}
            >{label}</button>
          ))}
        </div>
        {filters.length > 0 && (
          <label className="sr-only" htmlFor="knowledge-category">Chuyên mục</label>
        )}
        {filters.length > 0 && (
          <select id="knowledge-category"
            className="h-9 rounded-md border border-border bg-card px-2 text-xs"
            value={category} onChange={event => setCategory(event.target.value)}
          >
            <option value="">Mọi chuyên mục</option>
            {filters.map(filter => <option key={filter}>{filter}</option>)}
          </select>
        )}
        {editable && (
          <div className="flex gap-1">
            {statuses.map(([value, label]) => (
              <button key={value} type="button" aria-pressed={status === value}
                className={`rounded px-2.5 py-1.5 text-xs ${status === value
                  ? "bg-primary text-white" : "bg-secondary text-muted-foreground"}`}
                onClick={() => setStatus(value)}
              >{label}</button>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

export function KnowledgeResults({ loading, error, items, me, onOpen, onEdit }: {
  loading: boolean;
  error: boolean;
  items: KnowledgeItem[];
  me: ReturnType<typeof useAuth>["me"];
  onOpen: (item: KnowledgeItem) => void;
  onEdit: (item: KnowledgeItem) => void;
}) {
  if (loading) {
    return <p role="status" className="py-8 text-center text-sm text-muted-foreground">
      Đang tải thư viện…
    </p>;
  }
  if (error) {
    return <p role="alert" className="rounded-md bg-red-50 p-4 text-sm text-red-800">
      Không thể tải danh mục. Hãy kiểm tra kết nối rồi thử lại.
    </p>;
  }
  if (!items.length) {
    return <p className="rounded-lg border border-dashed border-border py-12 text-center
      text-sm text-muted-foreground">Chưa có nội dung phù hợp với bộ lọc.</p>;
  }
  return (
    <section className="grid min-w-0 gap-3 sm:grid-cols-2 xl:grid-cols-3">
      {items.map(item => (
        <KnowledgeCard
          key={item.id}
          item={item}
          canPractice={canPractice(me)}
          editable={canEditItem(me, item)}
          onOpen={() => onOpen(item)}
          onEdit={() => onEdit(item)}
        />
      ))}
    </section>
  );
}
