import * as React from "react";
import { BookOpen, Check, Copy, Database, FileSearch, FileText } from "lucide-react";

import { MessageContent } from "./MessageContent";
import type { AssistantCitation, AssistantMessage } from "./types";

interface MessageItemProps {
  message: AssistantMessage;
  isStreaming?: boolean;
}

let lastCopyAnnouncement = "";

function formatCitationTime(iso?: string): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return null;
  return new Intl.DateTimeFormat("vi-VN", {
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

function CitationBadge({ citation }: { citation: AssistantCitation }) {
  const time = formatCitationTime(citation.queried_at);
  const isSopRag = citation.source_type === "SOP_RAG";
  const Icon = isSopRag
    ? FileSearch
    : citation.source_type === "app_guide"
      ? BookOpen
      : citation.source_type === "sop_document" || citation.source_type === "knowledge_item"
        ? FileText
        : Database;

  return (
    <span
      className={`inline-flex max-w-full items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium ${
        isSopRag
          ? "border-primary/35 bg-primary/5 text-primary"
          : "border-border bg-background text-muted-foreground"
      }`}
      title={citation.reference ? `${citation.label} — ${citation.reference}` : citation.label}
      data-testid="assistant-citation-badge"
      data-source-type={citation.source_type}
    >
      <Icon className="size-3 shrink-0 text-primary" aria-hidden="true" />
      <span className="truncate">
        {isSopRag ? "Trích dẫn SOP: " : "Nguồn: "}
        {citation.label}
        {citation.reference ? ` (${citation.reference})` : ""}
        {time ? ` · ${time}` : ""}
      </span>
    </span>
  );
}

export function MessageItem({ message, isStreaming = false }: MessageItemProps) {
  const [copyState, setCopyState] = React.useState<"idle" | "copied" | "failed">("idle");
  const [statusText, setStatusText] = React.useState("");
  const timerRef = React.useRef<number | null>(null);

  React.useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  const handleCopy = async () => {
    const text = message.content.trim();
    if (!text) return;

    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
    }

    let ok = false;
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        ok = true;
      }
    } catch {
      ok = false;
    }

    let announcement = ok ? "Đã sao chép" : "Không thể sao chép";
    if (announcement === lastCopyAnnouncement) {
      announcement += "\u00A0";
    }
    lastCopyAnnouncement = announcement;

    setCopyState(ok ? "copied" : "failed");
    setStatusText("");
    window.requestAnimationFrame(() => {
      setStatusText(announcement);
    });

    timerRef.current = window.setTimeout(() => {
      setCopyState("idle");
      setStatusText("");
      timerRef.current = null;
    }, 2000);
  };

  if (message.role === "USER") {
    return (
      <div className="flex justify-end" data-testid="assistant-message-user">
        <div className="max-w-[85%] rounded-2xl rounded-br-sm bg-primary px-3 py-2 text-[12.5px] leading-[1.48] text-primary-foreground">
          <p className="whitespace-pre-wrap break-words">{message.content}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex justify-start" data-testid="assistant-message-assistant">
      <div className="min-w-0 w-full rounded-2xl rounded-bl-sm border border-border bg-card px-3 py-2 text-[12.5px]">
        <div className="mb-1.5 flex items-center justify-between gap-2">
          <span className="text-[11px] font-semibold text-primary">Trợ lý AI VIETQORA</span>
          {!isStreaming && message.content.trim().length > 0 ? (
            <span className="relative inline-flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => void handleCopy()}
                data-copied={copyState === "copied" ? "" : undefined}
                data-failed={copyState === "failed" ? "" : undefined}
                aria-label="Sao chép câu trả lời"
                className="inline-flex min-h-7 min-w-7 items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground active:scale-[0.98] motion-reduce:transform-none"
              >
                {copyState === "copied" ? (
                  <Check className="size-3.5 text-success" aria-hidden="true" />
                ) : (
                  <Copy className="size-3.5" aria-hidden="true" />
                )}
                <span>
                  {copyState === "copied"
                    ? "Đã chép"
                    : copyState === "failed"
                      ? "Lỗi chép"
                      : "Sao chép"}
                </span>
              </button>
              <span
                role="status"
                aria-live="polite"
                className="sr-only"
              >
                {statusText}
              </span>
            </span>
          ) : null}
        </div>

        {message.content.trim().length > 0 ? (
          <MessageContent content={message.content} />
        ) : isStreaming ? (
          <p className="text-xs text-muted-foreground">Đang tổng hợp câu trả lời…</p>
        ) : null}

        {message.citations.length > 0 ? (
          <div className="mt-2.5 flex flex-wrap gap-1.5 border-t border-border/70 pt-2">
            {message.citations.map((cit, idx) => (
              <CitationBadge key={`${cit.source_type}-${cit.label}-${idx}`} citation={cit} />
            ))}
          </div>
        ) : null}
      </div>
    </div>
  );
}
