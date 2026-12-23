import * as React from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  AlertCircle, History, Loader2, Plus, Send, Settings2, ShieldAlert, Sparkles, Square,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { useAuth } from "@/contexts/auth-context";
import { canAccessSystemAdmin, isSimplifiedRole } from "@/lib/navigation";
import { assistantApi } from "./api";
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
}

export default function AssistantDrawer({
  open,
  onClose,
  currentRoute,
  status,
}: AssistantDrawerProps) {
  const { me, sessionEpoch } = useAuth();
  const navigate = useNavigate();
  const simplified = isSimplifiedRole(me?.role);
  const canConfigureAi = canAccessSystemAdmin(me);
  const [historyOpen, setHistoryOpen] = React.useState(false);

  const bottomRef = React.useRef<HTMLDivElement | null>(null);
  const inputRef = React.useRef<HTMLTextAreaElement | null>(null);

  const chat = useAssistantChat({ open, currentRoute, status, sessionEpoch });

  React.useEffect(() => {
    if (!open) return;
    const rafId = window.requestAnimationFrame(() => inputRef.current?.focus());
    return () => window.cancelAnimationFrame(rafId);
  }, [open]);

  React.useEffect(() => {
    const prefersReduced =
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    bottomRef.current?.scrollIntoView({
      behavior: prefersReduced || chat.isStreaming ? "auto" : "smooth",
      block: "end",
    });
  }, [chat.messages, chat.activeToolLabel, chat.isStreaming]);

  const conversationsQuery = useQuery({
    queryKey: ["assistant-conversations", me?.tenant.id, me?.user.id],
    queryFn: () => assistantApi.listConversations(),
    enabled: open && historyOpen,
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

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      handleSend();
    }
  };

  const quotaBadge =
    !simplified || chat.quotaUsed >= chat.quotaLimit ? (
      <Badge
        variant={chat.quotaUsed >= chat.quotaLimit ? "destructive" : "outline"}
        className="font-mono text-[10px] tabular-nums"
      >
        {chat.quotaUsed}/{chat.quotaLimit} lượt hôm nay
      </Badge>
    ) : undefined;

  const handleFormSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    handleSend();
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      title="Trợ lý AI VIETQORA"
      description="Hỏi đáp HDSD, chuyên môn QLCL và dữ liệu vận hành theo quyền hiện tại"
      size="sm"
      badge={quotaBadge}
      footer={
        <form onSubmit={handleFormSubmit} className="w-full space-y-2">
          <div className="flex items-end gap-2">
            <label htmlFor="assistant-chat-input" className="sr-only">
              Nhập câu hỏi cho Trợ lý AI
            </label>
            <textarea
              ref={inputRef}
              id="assistant-chat-input"
              data-testid="assistant-chat-input"
              rows={2}
              maxLength={2000}
              value={chat.draft}
              onChange={(e) => chat.setDraft(e.target.value)}
              onKeyDown={handleKeyDown}
              disabled={chat.isStreaming || chat.loadingMessages}
              placeholder="Nhập câu hỏi về nội kiểm, kho, thiết bị hoặc SOP…"
              className="min-h-[44px] max-h-28 w-full resize-none rounded-md border border-input bg-card px-3 py-2 text-[13px] leading-snug text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60"
            />
            {chat.isStreaming ? (
              <Button
                type="button"
                variant="outline"
                size="icon"
                onClick={chat.stop}
                aria-label="Dừng trả lời"
                title="Dừng trả lời"
                className="h-10 w-10 shrink-0"
              >
                <Square className="size-3.5 fill-current" aria-hidden="true" />
              </Button>
            ) : (
              <Button
                type="submit"
                size="icon"
                disabled={chat.draft.trim().length === 0 || chat.loadingMessages}
                aria-label="Gửi câu hỏi"
                title="Gửi câu hỏi (Enter)"
                data-testid="assistant-send-button"
                className="h-10 w-10 shrink-0"
              >
                <Send className="size-4" aria-hidden="true" />
              </Button>
            )}
          </div>
          <div className="flex items-start justify-between gap-2 text-[11px] text-muted-foreground">
            <p className="flex items-start gap-1.5">
              <ShieldAlert className="mt-0.5 size-3.5 shrink-0 text-warning" aria-hidden="true" />
              <span>Chỉ mang tính tham khảo — không nhập thông tin bệnh nhân (tên, SĐT, CCCD, mã BN).</span>
            </p>
            <span className="shrink-0 font-mono text-[10px] tabular-nums">{chat.draft.length}/2000</span>
          </div>
        </form>
      }
    >
      <div className="flex min-h-full flex-col gap-3" data-testid="assistant-drawer-body">
        <div className="flex items-center justify-between gap-2 border-b border-border pb-2.5">
          <Button
            type="button"
            variant={historyOpen ? "secondary" : "outline"}
            size="sm"
            className="h-8 gap-1.5 text-xs"
            onClick={() => setHistoryOpen((prev) => !prev)}
            aria-expanded={historyOpen}
            data-testid="assistant-history-toggle"
          >
            <History className="size-3.5" aria-hidden="true" />
            <span>Lịch sử</span>
          </Button>
          <div className="flex items-center gap-1.5">
            {canConfigureAi ? (
              <Button type="button" variant="outline" size="sm" className="h-8 gap-1 text-xs" title="Cấu hình Trợ lý AI của Lab" data-testid="assistant-settings-shortcut" onClick={() => { onClose(); navigate("/system-admin?tab=ai"); }}>
                <Settings2 className="size-3.5" aria-hidden="true" />
                <span>Cấu hình</span>
              </Button>
            ) : null}
            <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 text-xs" onClick={handleNewChat} data-testid="assistant-new-chat">
              <Plus className="size-3.5" aria-hidden="true" />
              <span>Hội thoại mới</span>
            </Button>
          </div>
        </div>

        {historyOpen ? (
          <div className="rounded-lg border border-border bg-background/70 p-2.5">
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
            className="flex items-start gap-2 rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2.5 text-xs text-destructive"
          >
            <AlertCircle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span className="flex-1 leading-relaxed">{chat.errorBanner}</span>
          </div>
        ) : null}

        {chat.loadingMessages ? (
          <div className="flex flex-1 items-center justify-center gap-2 py-10 text-xs text-muted-foreground">
            <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
            <span>Đang tải tin nhắn…</span>
          </div>
        ) : chat.messages.length === 0 ? (
          <div className="flex flex-1 flex-col justify-center space-y-4 py-4">
            <div className="rounded-lg border border-border bg-background px-4 py-3.5">
              <div className="flex items-center gap-2 text-primary">
                <Sparkles className="size-4 shrink-0" aria-hidden="true" />
                <p className="text-xs font-semibold">Sẵn sàng hỗ trợ ca trực</p>
              </div>
              <p className="mt-1.5 text-xs leading-relaxed text-muted-foreground">
                Tôi có thể hướng dẫn thao tác trên màn hình hiện tại, giải thích quy tắc QLCL
                và tra cứu dữ liệu vận hành theo đúng phạm vi quyền của bạn.
              </p>
            </div>

            <div className="space-y-2">
              <p className="text-[11px] font-semibold text-muted-foreground">
                Gợi ý nhanh cho màn hình hiện tại
              </p>
              <div className="flex flex-col gap-1.5" data-testid="assistant-prompt-chips">
                {suggestions.map((item) => (
                  <button
                    key={item.label}
                    type="button"
                    disabled={chat.isStreaming || chat.loadingMessages}
                    onClick={() => handleSend(item.prompt)}
                    className="flex min-h-9 w-full items-center justify-between gap-2 rounded-md border border-border bg-card px-3 py-2 text-left text-xs font-medium text-foreground transition-colors hover:border-primary/40 hover:bg-accent/50 active:scale-[0.99] motion-reduce:transform-none"
                  >
                    <span>{item.label}</span>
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
              className="flex-1 space-y-3"
            >
              {chat.messages.map((msg, idx) => (
                <MessageItem
                  key={msg.id}
                  message={msg}
                  isStreaming={chat.isStreaming && idx === chat.messages.length - 1 && msg.role === "ASSISTANT"}
                />
              ))}
              <div ref={bottomRef} />
            </div>

            {chat.isStreaming && chat.activeToolLabel ? (
              <div
                role="status"
                aria-live="polite"
                data-testid="assistant-tool-status"
                className="inline-flex items-center gap-2 self-start rounded-md border border-primary/20 bg-accent/60 px-2.5 py-1.5 text-xs font-medium text-primary"
              >
                <Loader2 className="size-3.5 animate-spin shrink-0" aria-hidden="true" />
                <span>{chat.activeToolLabel}…</span>
              </div>
            ) : null}
          </>
        )}
      </div>
    </RightDrawer>
  );
}
