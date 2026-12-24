import * as React from "react";
import { Send, ShieldAlert, Square } from "lucide-react";

import { Button } from "@/components/ui/button";

export interface AssistantComposerProps {
  inputRef: React.RefObject<HTMLTextAreaElement | null>;
  draft: string;
  isStreaming: boolean;
  loadingMessages: boolean;
  onDraftChange: (value: string) => void;
  onSend: () => void;
  onStop: () => void;
}

export function AssistantComposer({
  inputRef,
  draft,
  isStreaming,
  loadingMessages,
  onDraftChange,
  onSend,
  onStop,
}: AssistantComposerProps) {
  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      onSend();
    }
  };

  const handleSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    onSend();
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="shrink-0 space-y-1.5 border-t border-border bg-card px-2.5 py-2"
    >
      <div className="flex items-end gap-1.5">
        <label htmlFor="assistant-chat-input" className="sr-only">
          Nhập câu hỏi cho Trợ lý AI
        </label>
        <textarea
          ref={inputRef}
          id="assistant-chat-input"
          data-testid="assistant-chat-input"
          rows={1}
          maxLength={2000}
          value={draft}
          onChange={(e) => onDraftChange(e.target.value)}
          onKeyDown={handleKeyDown}
          disabled={isStreaming || loadingMessages}
          placeholder="Nhập câu hỏi về nội kiểm, kho, thiết bị, SOP…"
          className="min-h-[36px] max-h-24 w-full resize-none rounded-xl border border-input bg-background px-3 py-2 text-[12.5px] leading-snug text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60"
        />
        {isStreaming ? (
          <Button
            type="button"
            variant="outline"
            size="icon"
            onClick={onStop}
            aria-label="Dừng trả lời"
            title="Dừng trả lời"
            className="h-9 w-9 shrink-0 rounded-xl"
          >
            <Square className="size-3.5 fill-current" aria-hidden="true" />
          </Button>
        ) : (
          <Button
            type="submit"
            size="icon"
            disabled={draft.trim().length === 0 || loadingMessages}
            aria-label="Gửi câu hỏi"
            title="Gửi câu hỏi (Enter)"
            data-testid="assistant-send-button"
            className="h-9 w-9 shrink-0 rounded-xl"
          >
            <Send className="size-3.5" aria-hidden="true" />
          </Button>
        )}
      </div>
      <div className="flex items-center justify-between gap-2 px-0.5 text-[10.5px] text-muted-foreground">
        <p className="flex min-w-0 items-center gap-1 truncate">
          <ShieldAlert className="size-3 shrink-0 text-warning" aria-hidden="true" />
          <span className="truncate">Không nhập họ tên, SĐT, CCCD hay mã BN.</span>
        </p>
        <span className="shrink-0 font-mono text-[10px] tabular-nums">{draft.length}/2000</span>
      </div>
    </form>
  );
}
