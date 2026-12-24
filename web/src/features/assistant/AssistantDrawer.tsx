import * as React from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  AlertCircle, History, Loader2, Maximize2, Minus, Plus, Send, Settings2, Sparkles, X,
} from "lucide-react";

import { useAuth } from "@/contexts/auth-context";
import { canAccessSystemAdmin, isSimplifiedRole } from "@/lib/navigation";
import { cn } from "@/lib/utils";
import { assistantApi } from "./api";
import { AssistantComposer } from "./AssistantComposer";
import { ConversationHistoryPanel } from "./ConversationHistoryPanel";
import { MessageItem } from "./MessageItem";
import { getSuggestedPrompts } from "./prompts";
import type { AssistantStatus } from "./types";
import { useAssistantChat } from "./useAssistantChat";

export interface AssistantDrawerProps {
  open: boolean;
  onClose: () => void;
  currentRoute: string;
  status: AssistantStatus;
  hasLockWarning?: boolean;
}

export default function AssistantDrawer({
  open,
  onClose,
  currentRoute,
  status,
  hasLockWarning = false,
}: AssistantDrawerProps) {
  const { me, sessionEpoch } = useAuth();
  const navigate = useNavigate();
  const simplified = isSimplifiedRole(me?.role);
  const canConfigureAi = canAccessSystemAdmin(me);
  const [historyOpen, setHistoryOpen] = React.useState(false);
  const [minimized, setMinimized] = React.useState(false);

  const bottomRef = React.useRef<HTMLDivElement | null>(null);
  const inputRef = React.useRef<HTMLTextAreaElement | null>(null);

  const chat = useAssistantChat({ open, currentRoute, status, sessionEpoch });

  React.useEffect(() => {
    if (!open) {
      setMinimized(false);
      return;
    }
    if (minimized) return;
    const rafId = window.requestAnimationFrame(() => inputRef.current?.focus());
    return () => window.cancelAnimationFrame(rafId);
  }, [open, minimized]);

  React.useEffect(() => {
    if (minimized) return;
    const prefersReduced =
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    bottomRef.current?.scrollIntoView({
      behavior: prefersReduced || chat.isStreaming ? "auto" : "smooth",
      block: "end",
    });
  }, [chat.messages, chat.activeToolLabel, chat.isStreaming, minimized]);

  const conversationsQuery = useQuery({
    queryKey: ["assistant-conversations", me?.tenant.id, me?.user.id],
    queryFn: () => assistantApi.listConversations(),
    enabled: open && !minimized && historyOpen,
    staleTime: 15_000,
  });

  const suggestions = React.useMemo(
    () => getSuggestedPrompts(currentRoute, me?.role),
    [currentRoute, me?.role],
  );

  const handleNewChat = () => {
    chat.resetConversation();
    setHistoryOpen(false);
    inputRef.current?.focus();
  };

  const handleSend = (overrideText?: string) => {
    setHistoryOpen(false);
    void chat.sendMessage(overrideText);
  };

  if (!open) return null;

  const showQuota = !simplified || chat.quotaUsed >= chat.quotaLimit;
  const quotaExceeded = chat.quotaUsed >= chat.quotaLimit;

  return (
    <aside
      aria-label="Trợ lý AI VIETQORA"
      data-testid="assistant-floating-panel"
      className={cn(
        "fixed right-3 z-30 flex flex-col overflow-hidden rounded-2xl border border-border/90 bg-card text-card-foreground shadow-[0_14px_38px_rgb(15_23_42/0.16),0_2px_8px_rgb(15_23_42/0.06)] transition-[height,width,bottom] duration-150 motion-reduce:transition-none sm:right-4",
        hasLockWarning ? "bottom-20" : "bottom-3 sm:bottom-4",
        minimized
          ? "h-11 w-[min(calc(100vw-1.5rem),280px)]"
          : "h-[min(calc(100dvh-5rem),540px)] w-[min(calc(100vw-1.5rem),372px)]",
      )}
    >
      <header className="flex h-11 shrink-0 items-center justify-between gap-2 bg-primary px-3.5 text-primary-foreground">
        <div className="flex min-w-0 items-center gap-2">
          <span className="flex size-6 shrink-0 items-center justify-center rounded-lg bg-white/15">
            <Sparkles className="size-3.5" aria-hidden="true" />
          </span>
          <span className="truncate text-[13px] font-semibold tracking-tight">
            Trợ lý AI VIETQORA
          </span>
          {showQuota ? (
            <span
              className={cn(
                "shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px] font-medium tabular-nums",
                quotaExceeded ? "bg-destructive text-white" : "bg-white/15 text-white/95",
              )}
              title="Hạn mức câu hỏi hôm nay"
            >
              {chat.quotaUsed}/{chat.quotaLimit}
            </span>
          ) : null}
          {chat.isStreaming ? (
            <Loader2 className="size-3 shrink-0 animate-spin text-white/80" aria-hidden="true" />
          ) : null}
        </div>
        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            onClick={() => setMinimized((prev) => !prev)}
            aria-label={minimized ? "Mở rộng khung chat" : "Thu gọn khung chat"}
            title={minimized ? "Mở rộng" : "Thu gọn"}
            data-testid="assistant-minimize-toggle"
            className="flex size-7 items-center justify-center rounded-md text-white/85 transition-colors hover:bg-white/15 hover:text-white"
          >
            {minimized ? <Maximize2 className="size-3.5" aria-hidden="true" /> : <Minus className="size-3.5" aria-hidden="true" />}
          </button>
          <button
            type="button"
            onClick={onClose}
            aria-label="Đóng Trợ lý AI"
            title="Đóng"
            data-testid="assistant-close-button"
            className="flex size-7 items-center justify-center rounded-md text-white/85 transition-colors hover:bg-white/15 hover:text-white"
          >
            <X className="size-4" aria-hidden="true" />
          </button>
        </div>
      </header>

      {!minimized ? (
        <>
          <div className="flex shrink-0 items-center justify-between gap-1.5 border-b border-border bg-card px-2.5 py-1.5">
            <button
              type="button"
              onClick={() => setHistoryOpen((prev) => !prev)}
              aria-expanded={historyOpen}
              data-testid="assistant-history-toggle"
              className={cn(
                "inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11px] font-medium transition-colors",
                historyOpen
                  ? "bg-accent text-primary"
                  : "text-muted-foreground hover:bg-secondary hover:text-foreground",
              )}
            >
              <History className="size-3.5" aria-hidden="true" />
              <span>Lịch sử</span>
            </button>
            <div className="flex items-center gap-1">
              {canConfigureAi ? (
                <button
                  type="button"
                  title="Cấu hình Trợ lý AI của Lab"
                  data-testid="assistant-settings-shortcut"
                  onClick={() => { onClose(); navigate("/system-admin?tab=ai"); }}
                  className="inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                >
                  <Settings2 className="size-3.5" aria-hidden="true" />
                  <span>Cấu hình</span>
                </button>
              ) : null}
              <button
                type="button"
                onClick={handleNewChat}
                data-testid="assistant-new-chat"
                className="inline-flex h-7 items-center gap-1 rounded-md border border-border bg-background px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-secondary"
              >
                <Plus className="size-3.5" aria-hidden="true" />
                <span>Mới</span>
              </button>
            </div>
          </div>

          <div
            className="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto overscroll-contain bg-background/70 px-3 py-2.5"
            data-testid="assistant-drawer-body"
          >
            {historyOpen ? (
              <div className="rounded-xl border border-border bg-card p-2">
                <ConversationHistoryPanel
                  conversations={conversationsQuery.data ?? []}
                  activeId={chat.conversationId}
                  loading={conversationsQuery.isLoading}
                  deletingId={chat.deletingId}
                  onSelect={(id) => {
                    setHistoryOpen(false);
                    void chat.selectConversation(id);
                  }}
                  onDelete={(id) => void chat.deleteConversation(id)}
                />
              </div>
            ) : null}

            {chat.errorBanner ? (
              <div
                role="alert"
                data-testid="assistant-error-banner"
                className="flex items-start gap-2 rounded-lg border border-destructive/30 bg-destructive/5 px-2.5 py-2 text-xs text-destructive"
              >
                <AlertCircle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                <span className="flex-1 leading-snug">{chat.errorBanner}</span>
              </div>
            ) : null}

            {chat.loadingMessages ? (
              <div className="flex flex-1 items-center justify-center gap-2 py-8 text-xs text-muted-foreground">
                <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
                <span>Đang tải tin nhắn…</span>
              </div>
            ) : chat.messages.length === 0 ? (
              <div className="flex flex-1 flex-col justify-center gap-3 py-2">
                <div className="rounded-xl border border-border bg-card px-3 py-2.5">
                  <p className="text-xs font-semibold text-primary">Sẵn sàng hỗ trợ ca trực</p>
                  <p className="mt-1 text-[11.5px] leading-relaxed text-muted-foreground">
                    Hỏi đáp thao tác màn hình hiện tại, quy tắc QLCL và tra cứu số liệu theo đúng quyền của bạn.
                  </p>
                </div>

                <div className="space-y-1.5">
                  <p className="px-0.5 text-[11px] font-medium text-muted-foreground">
                    Gợi ý nhanh cho trang này
                  </p>
                  <div className="flex flex-col gap-1.5" data-testid="assistant-prompt-chips">
                    {suggestions.map((item) => (
                      <button
                        key={item.label}
                        type="button"
                        disabled={chat.isStreaming || chat.loadingMessages}
                        onClick={() => handleSend(item.prompt)}
                        className="flex min-h-8 w-full items-center justify-between gap-2 rounded-lg border border-border bg-card px-2.5 py-1.5 text-left text-[11.5px] font-medium text-foreground transition-colors hover:border-primary/40 hover:bg-accent/50 active:scale-[0.99] motion-reduce:transform-none"
                      >
                        <span className="line-clamp-2">{item.label}</span>
                        <Send className="size-3 shrink-0 text-primary" aria-hidden="true" />
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            ) : (
              <>
                <div
                  role="log"
                  aria-label="Nội dung hội thoại Trợ lý AI"
                  aria-live="polite"
                  aria-busy={chat.isStreaming}
                  className="flex-1 space-y-2.5"
                >
                  {chat.messages.map((msg, idx) => (
                    <MessageItem
                      key={msg.id}
                      message={msg}
                      isStreaming={
                        chat.isStreaming &&
                        idx === chat.messages.length - 1 &&
                        msg.role === "ASSISTANT"
                      }
                    />
                  ))}
                  <div ref={bottomRef} />
                </div>

                {chat.isStreaming && chat.activeToolLabel ? (
                  <div
                    role="status"
                    aria-live="polite"
                    data-testid="assistant-tool-status"
                    className="inline-flex items-center gap-1.5 self-start rounded-full border border-primary/25 bg-accent/70 px-2.5 py-1 text-[11px] font-medium text-primary"
                  >
                    <Loader2 className="size-3 animate-spin shrink-0" aria-hidden="true" />
                    <span>{chat.activeToolLabel}…</span>
                  </div>
                ) : null}
              </>
            )}
          </div>

          <AssistantComposer
            inputRef={inputRef}
            draft={chat.draft}
            isStreaming={chat.isStreaming}
            loadingMessages={chat.loadingMessages}
            onDraftChange={chat.setDraft}
            onSend={() => handleSend()}
            onStop={chat.stop}
          />
        </>
      ) : null}
    </aside>
  );
}
