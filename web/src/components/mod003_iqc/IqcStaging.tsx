import { useRef, useState } from "react";
import { useInfiniteQuery, useQuery, useQueryClient } from "@tanstack/react-query";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { apiClient } from "@/lib/api";
import type { IqcAutoSource, IqcInboxResponse, IqcRunResultDto, IqcSharedFilters, IqcStagedBatchDto } from "@/lib/types";
import { formatDateTimeVn } from "./constants";
import { IqcGrade, IqcRejectConfirm, IqcSavedRuns, IqcStatus, IqcSummary, type IqcSavedRun } from "./IqcReview";

interface Review {
  batch: IqcStagedBatchDto;
  result: IqcRunResultDto;
}

function StagedLevels({ batch, result }: { batch: IqcStagedBatchDto; result?: IqcRunResultDto }) {
  return (
    <ul className="divide-y text-sm">
      {batch.points.map((point) => {
        const grade = result?.points.find((item) => item.chain_id === point.chain_id);
        return (
          <li key={point.chain_id} className="flex flex-wrap items-center gap-x-3 gap-y-1 py-1.5">
            <span>L{point.level_no} · {point.lot_number}</span>
            <span className="text-right font-medium tabular-nums">{point.qual_value ?? point.value ?? "—"}</span>
            {grade && <IqcGrade point={grade} />}
          </li>
        );
      })}
    </ul>
  );
}

function StagedRow({ batch, canManage, onReview }: {
  batch: IqcStagedBatchDto; canManage: boolean; onReview: (review: Review) => void;
}) {
  const preview = useQuery({
    queryKey: ["mod003-iqc", "stage-preview", batch.id, batch.points],
    queryFn: () => apiClient.previewIqcStagedRun(batch.id),
    staleTime: 15_000,
    retry: false,
  });

  return (
    <li className="space-y-1 px-3 py-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="text-sm">
          <strong>{batch.test_code} · {batch.test_name}</strong>
          <p className="text-xs text-muted-foreground tabular-nums">{batch.equipment_name} · {formatDateTimeVn(batch.measured_at)}
            {batch.method_name && ` · ${batch.method_name}`}</p>
        </div>
        {preview.data && <IqcStatus status={preview.data.status} />}
        {canManage && preview.data && (
          <Button type="button" variant="outline" size="sm" onClick={() => {
            if (preview.data) onReview({ batch, result: preview.data });
          }}>Duyệt lượt</Button>
        )}
      </div>
      <StagedLevels batch={batch} result={preview.data} />
      {preview.isPending && <span role="status" className="text-xs">Đang đánh giá…</span>}
      {preview.error && (
        <p className="text-xs text-destructive">{preview.error.message} <Button type="button" variant="link" size="sm"
          onClick={() => void preview.refetch()}>Thử lại</Button></p>
      )}
    </li>
  );
}

export function IqcStaging({ source, filters, canManage, hasCapaModule, onBusy }: {
  source: IqcAutoSource;
  filters: IqcSharedFilters;
  canManage: boolean;
  hasCapaModule: boolean;
  onBusy: (busy: boolean) => void;
}) {
  const client = useQueryClient();
  const inbox = useInfiniteQuery({
    queryKey: ["mod003-iqc", "staging", source, filters],
    queryFn: ({ pageParam }) => apiClient.getIqcInbox(source, filters, pageParam),
    initialPageParam: null as IqcInboxResponse["next_cursor"],
    getNextPageParam: (page) => page.next_cursor,
    refetchInterval: 15_000,
  });
  const connection = inbox.data?.pages[0].connected;
  const [approvedIds, setApprovedIds] = useState<Set<string>>(() => new Set());
  const items = (inbox.data?.pages.flatMap((page) => page.items) ?? []).filter(
    (batch) => !approvedIds.has(batch.id),
  );
  const [review, setReview] = useState<Review | null>(null);
  const [confirmReject, setConfirmReject] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const busy = useRef(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState<IqcSavedRun[]>([]);

  async function approve() {
    if (busy.current || !review || !canManage) return;
    busy.current = true;
    setSubmitting(true);
    onBusy(true);
    setError("");
    const { batch, result } = review;
    try {
      const savedResult = await apiClient.approveIqcStagedRun(batch.id, result.review_key);
      setApprovedIds((previous) => {
        const next = new Set(previous);
        next.add(batch.id);
        return next;
      });
      setSaved([{ name: batch.test_code, result: savedResult }]);
      setReview(null);
      void client.invalidateQueries({
        queryKey: ["mod003-iqc"],
        predicate: (query) =>
          !(query.queryKey[1] === "stage-preview" && query.queryKey[2] === batch.id),
      });
    } catch (error) {
      setReview(null);
      setError(error instanceof Error ? error.message : "Không thể duyệt lượt IQC.");
      void client.invalidateQueries({
        queryKey: ["mod003-iqc"],
        predicate: (query) =>
          !(query.queryKey[1] === "stage-preview" && query.queryKey[2] === batch.id),
      });
    } finally {
      busy.current = false;
      setConfirmReject(false);
      setSubmitting(false);
      onBusy(false);
    }
  }

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border bg-card p-3">
        <h3 className="text-sm font-semibold">Kết quả chờ duyệt</h3>
        {typeof connection === "boolean" && <div className="flex flex-wrap items-center gap-1.5 text-xs">
          Cầu nối phòng xét nghiệm
          <Badge variant={connection ? "success" : "secondary"}>
            {connection ? "Có tín hiệu" : "Chưa kết nối"}
          </Badge>
        </div>}
        <Button type="button" variant="outline" size="sm" onClick={() => void inbox.refetch()} disabled={inbox.isFetching}>Làm mới</Button>
      </div>
      {inbox.isPending && <p role="status" className="text-sm">Đang tải hàng chờ…</p>}
      {inbox.error && <p role="alert" className="text-sm text-destructive">{inbox.error.message}</p>}
      {error && <p role="alert" className="text-sm text-destructive">{error}</p>}
      {inbox.data && items.length === 0 && <p className="text-sm text-muted-foreground">Chưa có kết quả chờ duyệt.</p>}
      {items.length > 0 && (
        <ul className="divide-y rounded-md border bg-card">
          {items.map((batch) => (
            <StagedRow key={batch.id} batch={batch} canManage={canManage}
              onReview={(value) => { setError(""); setReview(value); }} />
          ))}
        </ul>
      )}
      {inbox.hasNextPage && <Button type="button" variant="outline" size="sm" disabled={inbox.isFetching}
        onClick={() => { if (!inbox.isFetching) void inbox.fetchNextPage(); }}>
        {inbox.isFetchingNextPage ? "Đang tải…" : "Xem thêm lượt chờ"}
      </Button>}
      <IqcSavedRuns runs={saved} hasCapaModule={hasCapaModule} />
      <RightDrawer open={review !== null} onClose={() => setReview(null)} title="Duyệt kết quả nội kiểm"
        description={review ? `${review.batch.test_code} · ${review.batch.equipment_name}` : undefined}
        preventClose={submitting} footer={
          <div className="flex w-full flex-wrap items-center justify-between gap-2">
            {review && <IqcSummary results={[review.result]} />}
            <Button type="button" disabled={submitting || !review} onClick={() => {
              if (review?.result.status === "REJECT") setConfirmReject(true);
              else void approve();
            }}>{submitting ? "Đang duyệt…" : "Duyệt và lưu"}</Button>
          </div>
        }>
        {review && <StagedLevels batch={review.batch} result={review.result} />}
      </RightDrawer>
      <IqcRejectConfirm count={confirmReject ? 1 : 0} approval busy={submitting} onClose={() => setConfirmReject(false)}
        onSave={approve} hasCapaModule={hasCapaModule} />
    </div>
  );
}
