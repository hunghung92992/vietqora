import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { useAuth } from "@/contexts/auth-context";
import type { KnowledgeSummary } from "./types";
import { knowledgeApi } from "./api";
import { MODULES } from "./moduleConfig";
import { canEditModule, canViewLabCmeSummary } from "./permissions";
import { KnowledgeDetailDrawer } from "./KnowledgeDetailDrawer";
import { KnowledgeStudioDrawer } from "./KnowledgeStudioDrawer";
import type { KnowledgeItem, KnowledgeScope, KnowledgeStatus, ModuleCode } from "./types";
import { KnowledgeFilters, KnowledgeResults } from "./KnowledgePortalParts";

const norm = (value: string) => value.normalize("NFD")
  .replace(/[đĐ]/g, "d")
  .replace(/[\u0300-\u036f]/g, "")
  .toLocaleLowerCase("vi");

interface Props {
  moduleCode: ModuleCode;
}

export function KnowledgePortalView({ moduleCode }: Props) {
  const { me } = useAuth();
  const config = MODULES[moduleCode];
  const editable = canEditModule(me, moduleCode);
  const canReview = canViewLabCmeSummary(me);
  const [search, setSearch] = useState("");
  const [scope, setScope] = useState<KnowledgeScope>("ALL");
  const [category, setCategory] = useState("");
  const [status, setStatus] = useState<KnowledgeStatus>("PUBLISHED");
  const [active, setActive] = useState<KnowledgeItem | null>(null);
  const [editing, setEditing] = useState<KnowledgeItem | null>(null);
  const [studioOpen, setStudioOpen] = useState(false);

  const list = useQuery({
    queryKey: ["knowledge-items", moduleCode, scope, status, search],
    queryFn: () => knowledgeApi.list(moduleCode, scope, status, search),
  });
  const summary = useQuery({
    queryKey: ["knowledge-summary"],
    queryFn: knowledgeApi.summary,
  });
  const lab = useQuery({
    queryKey: ["knowledge-lab-summary"],
    queryFn: knowledgeApi.labSummary,
    enabled: canReview,
  });
  const items = useMemo(() => (list.data ?? []).filter(item => {
    const content = JSON.stringify(item.content_json);
    return norm(`${item.title} ${content}`).includes(norm(search))
      && (!category || norm(content).includes(norm(category)));
  }), [list.data, search, category]);

  return (
    <div className="mx-auto w-full max-w-7xl space-y-5 px-3 py-5 sm:px-5">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-xs font-medium uppercase tracking-wide text-primary">
            Thư viện & Tri thức
          </p>
          <h1 className="mt-1 text-xl font-semibold tracking-tight">{config.title}</h1>
          <p className="mt-1 text-sm text-muted-foreground">
            Tra cứu, cập nhật kiến thức và tự luyện CME.
          </p>
        </div>
        {editable && (
          <Button onClick={() => { setEditing(null); setStudioOpen(true); }}>
            <span aria-hidden="true">＋</span> Tạo nội dung
          </Button>
        )}
      </header>

      <CmeSummary summary={summary.data} canReview={canReview} labRows={lab.data ?? []}
        moduleCode={moduleCode}
      />
      {canReview && lab.data && <LabSummaryTable rows={lab.data} />}
      <KnowledgeFilters
        search={search}
        setSearch={setSearch}
        scope={scope}
        setScope={setScope}
        category={category}
        setCategory={setCategory}
        status={status}
        setStatus={setStatus}
        filters={config.filters}
        editable={editable}
      />
      <KnowledgeResults
        loading={list.isLoading}
        error={list.isError}
        items={items}
        me={me}
        onOpen={setActive}
        onEdit={item => { setEditing(item); setStudioOpen(true); }}
      />
      <KnowledgeDetailDrawer item={active} open={Boolean(active)} onClose={() => setActive(null)} />
      <KnowledgeStudioDrawer moduleCode={moduleCode} item={editing} open={studioOpen}
        onClose={() => setStudioOpen(false)} globalAllowed={me?.role === "SUPER_ADMIN"}
      />
    </div>
  );
}

function CmeSummary({ summary, canReview, labRows, moduleCode }: {
  summary: KnowledgeSummary | undefined;
  canReview: boolean;
  labRows: Array<{ module_code: ModuleCode; completion_pct: number; completed: number }>;
  moduleCode: ModuleCode;
}) {
  const labRow = labRows.find(row => row.module_code === moduleCode);
  return (
    <section className="grid gap-3 sm:grid-cols-2">
      <article className="rounded-lg border border-border bg-card p-4">
        <p className="text-xs text-muted-foreground">Tiến độ tự luyện CME</p>
        <p className="mt-1 text-2xl font-semibold tabular-nums">
          {summary?.cme.completed ?? 0}
          <span className="ml-1 text-sm font-normal text-muted-foreground">lượt</span>
        </p>
        <p className="text-xs text-muted-foreground">
          Điểm trung bình {summary?.cme.average_score_pct == null
            ? "—" : `${Math.round(summary.cme.average_score_pct)}%`}
        </p>
      </article>
      {canReview && (
        <article className="rounded-lg border border-border bg-card p-4">
          <p className="text-xs text-muted-foreground">Hoàn thành trong Lab</p>
          {labRow && (
            <p className="mt-1 text-2xl font-semibold tabular-nums">
              {Math.round(labRow.completion_pct)}%
              <span className="text-xs font-normal"> · {labRow.completed} lượt</span>
            </p>
          )}
        </article>
      )}
    </section>
  );
}

function LabSummaryTable({ rows }: {
  rows: Array<{
    module_code: ModuleCode;
    completed: number;
    eligible_users: number;
    completion_pct: number;
    average_score_pct: number | null;
  }>;
}) {
  return (
    <section className="overflow-hidden rounded-lg border border-border bg-card">
      <h2 className="px-4 py-3 text-sm font-semibold">Tóm tắt CME toàn Lab</h2>
      <div className="overflow-x-auto">
        <table className="w-full min-w-[520px] text-left text-xs">
          <caption className="sr-only">
            Tỷ lệ hoàn thành và điểm tự luyện theo phân hệ tri thức
          </caption>
          <thead className="bg-secondary text-muted-foreground">
            <tr>
              <th scope="col" className="px-4 py-2">Phân hệ</th>
              <th scope="col" className="px-4 py-2 text-right">Người hoàn thành</th>
              <th scope="col" className="px-4 py-2 text-right">Tỷ lệ</th>
              <th scope="col" className="px-4 py-2 text-right">Điểm TB</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(row => (
              <tr key={row.module_code} className="border-t border-border">
                <th scope="row" className="px-4 py-2 font-medium">
                  {MODULES[row.module_code].shortTitle}
                </th>
                <td className="px-4 py-2 text-right tabular-nums">
                  {row.completed}/{row.eligible_users}
                </td>
                <td className="px-4 py-2 text-right tabular-nums">
                  {Math.round(row.completion_pct)}%
                </td>
                <td className="px-4 py-2 text-right tabular-nums">
                  {row.average_score_pct == null ? "—" : `${Math.round(row.average_score_pct)}%`}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

