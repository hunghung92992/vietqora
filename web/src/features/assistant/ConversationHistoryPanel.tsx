import * as React from "react";
import { Loader2, MessageSquare, Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { ConversationSummary } from "./types";

interface ConversationHistoryPanelProps {
  conversations: ConversationSummary[];
  activeId: string | null;
  loading: boolean;
  deletingId: string | null;
  onSelect: (id: string) => void;
  onDelete: (id: string) => void;
}

function formatShortDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return new Intl.DateTimeFormat("vi-VN", {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

export function ConversationHistoryPanel({
  conversations,
  activeId,
  loading,
  deletingId,
  onSelect,
  onDelete,
}: ConversationHistoryPanelProps) {
  const [confirmDeleteId, setConfirmDeleteId] = React.useState<string | null>(null);

  if (loading) {
    return (
      <div className="flex items-center justify-center gap-2 py-6 text-xs text-muted-foreground">
        <Loader2 className="size-3.5 animate-spin text-primary" aria-hidden="true" />
        <span>Đang tải lịch sử hội thoại…</span>
      </div>
    );
  }

  if (conversations.length === 0) {
    return (
      <p className="py-5 text-center text-xs text-muted-foreground">
        Chưa có hội thoại nào được lưu.
      </p>
    );
  }

  return (
    <ul className="max-h-60 space-y-1 overflow-y-auto overscroll-contain pr-0.5" aria-label="Danh sách hội thoại gần đây">
      {conversations.map((conv) => {
        const isActive = conv.id === activeId;
        const isConfirming = confirmDeleteId === conv.id;
        const isDeleting = deletingId === conv.id;

        return (
          <li
            key={conv.id}
            className={cn(
              "rounded-md border px-2.5 py-2 transition-colors",
              isActive
                ? "border-primary/40 bg-accent/60"
                : "border-border bg-card hover:bg-secondary/60",
            )}
          >
            <div className="flex items-start justify-between gap-2">
              <button
                type="button"
                onClick={() => {
                  setConfirmDeleteId(null);
                  onSelect(conv.id);
                }}
                className="flex min-w-0 flex-1 items-start gap-2 text-left"
              >
                <MessageSquare
                  className="mt-0.5 size-3.5 shrink-0 text-primary"
                  aria-hidden="true"
                />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-xs font-medium text-foreground">
                    {conv.title}
                  </span>
                  <span className="block text-[11px] text-muted-foreground tabular-nums">
                    {formatShortDate(conv.updated_at)}
                  </span>
                </span>
              </button>

              {!isConfirming ? (
                <button
                  type="button"
                  onClick={() => setConfirmDeleteId(conv.id)}
                  disabled={deletingId !== null}
                  aria-label={`Xóa hội thoại ${conv.title}`}
                  className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-destructive/10 hover:text-destructive"
                >
                  <Trash2 className="size-3.5" aria-hidden="true" />
                </button>
              ) : null}
            </div>

            {isConfirming ? (
              <div className="mt-2 flex items-center justify-between gap-2 border-t border-border/70 pt-2 text-[11px]">
                <span className="text-destructive">Xóa vĩnh viễn hội thoại này?</span>
                <div className="flex items-center gap-1.5">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-6 px-2 text-[11px]"
                    disabled={isDeleting}
                    onClick={() => setConfirmDeleteId(null)}
                  >
                    Hủy
                  </Button>
                  <Button
                    type="button"
                    variant="destructive"
                    size="sm"
                    className="h-6 px-2 text-[11px]"
                    disabled={isDeleting}
                    onClick={() => {
                      setConfirmDeleteId(null);
                      onDelete(conv.id);
                    }}
                  >
                    {isDeleting ? (
                      <Loader2 className="size-3 animate-spin" aria-hidden="true" />
                    ) : (
                      "Xóa"
                    )}
                  </Button>
                </div>
              </div>
            ) : null}
          </li>
        );
      })}
    </ul>
  );
}
