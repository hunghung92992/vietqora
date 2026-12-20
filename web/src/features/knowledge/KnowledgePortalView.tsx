import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Search } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useAuth } from "@/contexts/auth-context";
import { knowledgeApi } from "./api";
import { KnowledgeDetailDrawer } from "./KnowledgeDetailDrawer";
import { KnowledgeModuleResults } from "./KnowledgeLayouts";
import { KnowledgeStudioDrawer } from "./KnowledgeStudioDrawer";
import { MODULES } from "./moduleConfig";
import { canEditModule } from "./permissions";
import type { KnowledgeItem, KnowledgeScope, KnowledgeStatus, ModuleCode } from "./types";
import { normalizeVietnamese } from "./utils";

interface Props {
  moduleCode: ModuleCode;
}

const SCOPES: Array<[KnowledgeScope, string]> = [
  ["ALL", "Tất cả"],
  ["GLOBAL", "Hệ thống"],
  ["LAB", "Nội bộ Lab"],
];
const STATUSES: Array<[KnowledgeStatus, string]> = [
  ["PUBLISHED", "Đã xuất bản"],
  ["DRAFT", "Bản nháp"],
  ["ARCHIVED", "Lưu trữ"],
];

function matchesFilter(item: KnowledgeItem, filter: string): boolean {
  if (!filter) return true;
  const target = normalizeVietnamese(filter);
  const content = normalizeVietnamese(`${item.title} ${JSON.stringify(item.content_json)}`);
  return content.includes(target);
}

export function KnowledgePortalView({ moduleCode }: Props) {
  const { me } = useAuth();
  const config = MODULES[moduleCode];
  const editable = canEditModule(me, moduleCode);
  const tenantId = me?.tenant.id ?? "";

  const [search, setSearch] = useState("");
  const [scope, setScope] = useState<KnowledgeScope>("ALL");
  const [category, setCategory] = useState("");
  const [status, setStatus] = useState<KnowledgeStatus>("PUBLISHED");
  const [active, setActive] = useState<KnowledgeItem | null>(null);
  const [editing, setEditing] = useState<KnowledgeItem | null>(null);
  const [studioOpen, setStudioOpen] = useState(false);

  const list = useQuery({
    queryKey: ["knowledge-items", tenantId, moduleCode, scope, status, search],
    queryFn: () => knowledgeApi.list(moduleCode, scope, status, search),
  });

  const baseItems = useMemo(() => {
    const query = normalizeVietnamese(search);
    return (list.data ?? []).filter((item) => {
      if (!query) return true;
      return normalizeVietnamese(`${item.title} ${JSON.stringify(item.content_json)}`).includes(query);
    });
  }, [list.data, search]);

  const items = useMemo(
    () => baseItems.filter((item) => matchesFilter(item, category)),
    [baseItems, category],
  );

  const filterCounts = useMemo(() => {
    const map: Record<string, number> = {};
    for (const filter of config.filters) {
      map[filter] = baseItems.filter((item) => matchesFilter(item, filter)).length;
    }
    return map;
  }, [baseItems, config.filters]);

  const showPills = moduleCode === "MOD-005" || moduleCode === "MOD-006" || moduleCode === "MOD-010";
  const showSearch = moduleCode === "MOD-006" || moduleCode === "MOD-008";

  return (
    <div className="mx-auto w-full max-w-7xl space-y-4 px-3 py-5 sm:px-5">
      <header className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-card p-4">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <h1 className="text-xl font-semibold tracking-tight text-foreground">{config.title}</h1>
            {moduleCode === "MOD-006" ? (
              <span className="text-xs font-medium text-muted-foreground tabular-nums">
                {baseItems.length} xét nghiệm
              </span>
            ) : null}
          </div>
          {moduleCode === "MOD-007" ? (
            <p className="mt-1.5 border-t border-border pt-2 text-sm text-muted-foreground">
              Trực quan hóa quy trình, nguyên lý phản ứng và mô hình 3D tương tác.
            </p>
          ) : null}
        </div>
        {editable ? (
          <Button type="button" size="sm" onClick={() => { setEditing(null); setStudioOpen(true); }}>
            <span aria-hidden="true">＋</span> Tạo nội dung
          </Button>
        ) : null}
      </header>

      {showSearch ? (
        <section className="flex flex-wrap items-center gap-3 rounded-lg border border-border bg-card p-3" aria-label="Tìm kiếm và lọc">
          <label className="relative min-w-[240px] flex-1">
            <Search className="pointer-events-none absolute left-3 top-2.5 size-4 text-muted-foreground" aria-hidden="true" />
            <Input
              className="pl-9"
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder={
                moduleCode === "MOD-006"
                  ? "Tìm xét nghiệm, tên viết tắt, tên thường gọi…"
                  : "Tìm theo tên, số hiệu, cơ quan, chủ đề…"
              }
              aria-label="Tìm kiếm nội dung"
            />
          </label>
          {moduleCode === "MOD-008" ? (
            <>
              <select
                aria-label="Tình trạng hiệu lực"
                className="h-9 rounded-md border border-input bg-card px-3 text-xs"
                value={category}
                onChange={(event) => setCategory(event.target.value)}
              >
                <option value="">Mọi tình trạng</option>
                {config.filters.map((filter) => <option key={filter} value={filter}>{filter}</option>)}
              </select>
              <span className="text-xs font-medium text-muted-foreground tabular-nums">
                {items.length} văn bản
              </span>
            </>
          ) : null}
        </section>
      ) : null}

      {showPills && config.filters.length > 0 ? (
        <nav aria-label="Lọc theo chuyên ngành" className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            aria-pressed={category === ""}
            onClick={() => setCategory("")}
            className={`inline-flex min-h-9 items-center gap-1.5 rounded-full border px-3.5 text-xs font-medium transition-colors ${
              category === ""
                ? "border-primary bg-primary text-white"
                : "border-border bg-card text-foreground hover:border-primary/40"
            }`}
          >
            Tất cả <span className="opacity-80 tabular-nums">{baseItems.length}</span>
          </button>
          {config.filters.map((filter) => (
            <button
              key={filter}
              type="button"
              aria-pressed={category === filter}
              onClick={() => setCategory(filter)}
              className={`inline-flex min-h-9 items-center gap-1.5 rounded-full border px-3.5 text-xs font-medium transition-colors ${
                category === filter
                  ? "border-primary bg-primary text-white"
                  : "border-border bg-card text-foreground hover:border-primary/40"
              }`}
            >
              {filter} <span className="opacity-75 tabular-nums">{filterCounts[filter] ?? 0}</span>
            </button>
          ))}
        </nav>
      ) : null}

      {editable ? (
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <div className="flex rounded-md bg-secondary p-0.5" aria-label="Phạm vi nội dung">
            {SCOPES.map(([value, label]) => (
              <button
                key={value}
                type="button"
                aria-pressed={scope === value}
                className={`rounded px-2.5 py-1 ${scope === value ? "bg-card text-primary shadow-sm" : "text-muted-foreground"}`}
                onClick={() => setScope(value)}
              >
                {label}
              </button>
            ))}
          </div>
          <div className="flex gap-1" aria-label="Trạng thái xuất bản">
            {STATUSES.map(([value, label]) => (
              <button
                key={value}
                type="button"
                aria-pressed={status === value}
                className={`rounded px-2.5 py-1 ${status === value ? "bg-primary text-white" : "bg-secondary text-muted-foreground"}`}
                onClick={() => setStatus(value)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      ) : null}

      {list.isLoading ? (
        <p role="status" className="py-10 text-center text-sm text-muted-foreground">Đang tải dữ liệu…</p>
      ) : list.isError ? (
        <p role="alert" className="rounded-md bg-red-50 p-4 text-sm text-red-800">
          Không thể tải danh mục. Hãy kiểm tra kết nối rồi thử lại.
        </p>
      ) : (
        <KnowledgeModuleResults
          moduleCode={moduleCode}
          items={items}
          me={me}
          onOpen={setActive}
          onEdit={(item) => { setEditing(item); setStudioOpen(true); }}
        />
      )}

      <KnowledgeDetailDrawer item={active} open={Boolean(active)} onClose={() => setActive(null)} />
      <KnowledgeStudioDrawer
        moduleCode={moduleCode}
        item={editing}
        open={studioOpen}
        onClose={() => setStudioOpen(false)}
        globalAllowed={me?.role === "SUPER_ADMIN"}
      />
    </div>
  );
}
