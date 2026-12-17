import * as React from "react";
import { useQueryClient } from "@tanstack/react-query";

import { ApiError } from "@/lib/api";
import { assistantApi, streamAssistantChat } from "./api";
import { sanitizeRouteForApi } from "./prompts";
import type { AssistantMessage, AssistantStatus } from "./types";

interface UseAssistantChatOptions {
  open: boolean;
  currentRoute: string;
  status: AssistantStatus;
  sessionEpoch: number;
}

function makeTempMsg(id: string, role: "USER" | "ASSISTANT", content: string): AssistantMessage {
  return {
    id,
    role,
    content,
    citations: [],
    tools_used: [],
    token_in: null,
    token_out: null,
    created_at: new Date().toISOString(),
  };
}

function dropEmptyPlaceholder(msgs: AssistantMessage[], placeholderId: string | null): AssistantMessage[] {
  if (!placeholderId) return msgs;
  return msgs.filter((m) => !(m.id === placeholderId && m.content.trim().length === 0));
}

export function useAssistantChat({ open, currentRoute, status, sessionEpoch }: UseAssistantChatOptions) {
  const queryClient = useQueryClient();

  const [conversationId, setConversationId] = React.useState<string | null>(null);
  const [messages, setMessages] = React.useState<AssistantMessage[]>([]);
  const [draft, setDraft] = React.useState("");
  const [isStreaming, setIsStreaming] = React.useState(false);
  const [activeToolLabel, setActiveToolLabel] = React.useState<string | null>(null);
  const [errorBanner, setErrorBanner] = React.useState<string | null>(null);
  const [loadingMessages, setLoadingMessages] = React.useState(false);
  const [deletingId, setDeletingId] = React.useState<string | null>(null);
  const [quotaUsed, setQuotaUsed] = React.useState(status.daily_used);
  const [quotaLimit, setQuotaLimit] = React.useState(status.daily_limit);

  const abortRef = React.useRef<AbortController | null>(null);
  const activePlaceholderRef = React.useRef<string | null>(null);
  const loadSeqRef = React.useRef(0);
  const conversationIdRef = React.useRef<string | null>(conversationId);
  conversationIdRef.current = conversationId;

  React.useEffect(() => {
    setQuotaUsed(status.daily_used);
    setQuotaLimit(status.daily_limit);
  }, [status.daily_used, status.daily_limit]);

  React.useEffect(() => {
    abortRef.current?.abort();
    abortRef.current = null;
    activePlaceholderRef.current = null;
    loadSeqRef.current += 1;
    setIsStreaming(false);
    setActiveToolLabel(null);
    setConversationId(null);
    setMessages([]);
    setDraft("");
    setErrorBanner(null);
  }, [sessionEpoch]);

  React.useEffect(() => {
    if (!open && abortRef.current) {
      abortRef.current.abort();
      abortRef.current = null;
      const pid = activePlaceholderRef.current;
      activePlaceholderRef.current = null;
      setMessages((prev) => dropEmptyPlaceholder(prev, pid));
      setIsStreaming(false);
      setActiveToolLabel(null);
    }
  }, [open]);

  React.useEffect(() => () => abortRef.current?.abort(), []);

  const stop = React.useCallback(() => {
    abortRef.current?.abort();
    abortRef.current = null;
    const pid = activePlaceholderRef.current;
    activePlaceholderRef.current = null;
    setMessages((prev) => dropEmptyPlaceholder(prev, pid));
    setIsStreaming(false);
    setActiveToolLabel(null);
  }, []);

  const resetConversation = React.useCallback(() => {
    stop();
    loadSeqRef.current += 1;
    setLoadingMessages(false);
    setConversationId(null);
    setMessages([]);
    setErrorBanner(null);
  }, [stop]);

  const selectConversation = React.useCallback(
    async (id: string) => {
      stop();
      setErrorBanner(null);
      setLoadingMessages(true);
      const seq = ++loadSeqRef.current;
      try {
        const loaded = await assistantApi.listMessages(id);
        if (loadSeqRef.current !== seq) return;
        setConversationId(id);
        setMessages(loaded);
      } catch (err) {
        if (loadSeqRef.current !== seq) return;
        setErrorBanner(err instanceof Error ? err.message : "Không thể tải nội dung hội thoại.");
      } finally {
        if (loadSeqRef.current === seq) setLoadingMessages(false);
      }
    },
    [stop],
  );

  const deleteConversation = React.useCallback(
    async (id: string) => {
      if (conversationIdRef.current === id) {
        stop();
        loadSeqRef.current += 1;
        setLoadingMessages(false);
      }
      setDeletingId(id);
      setErrorBanner(null);
      try {
        await assistantApi.deleteConversation(id);
        if (conversationIdRef.current === id) {
          loadSeqRef.current += 1;
          setConversationId(null);
          setMessages([]);
        }
        await queryClient.invalidateQueries({ queryKey: ["assistant-conversations"] });
      } catch (err) {
        setErrorBanner(err instanceof Error ? err.message : "Không thể xóa hội thoại.");
      } finally {
        setDeletingId((prev) => (prev === id ? null : prev));
      }
    },
    [queryClient, stop],
  );

  const sendMessage = React.useCallback(
    async (overrideText?: string) => {
      const text = (overrideText ?? draft).trim();
      if (!text || isStreaming || loadingMessages || abortRef.current !== null) return;

      loadSeqRef.current += 1;
      setErrorBanner(null);
      const previousDraft = draft;
      setDraft("");

      const tempUserId = `temp-user-${Date.now()}`;
      const tempAssistantId = `temp-asst-${Date.now()}`;
      const userMsg = makeTempMsg(tempUserId, "USER", text);
      const assistantPlaceholder = makeTempMsg(tempAssistantId, "ASSISTANT", "");

      setMessages((prev) => [...prev, userMsg, assistantPlaceholder]);
      setIsStreaming(true);
      setActiveToolLabel(null);

      const controller = new AbortController();
      abortRef.current = controller;
      activePlaceholderRef.current = tempAssistantId;
      let receivedAnyEvent = false;
      let receivedDone = false;
      let receivedError = false;
      const isStale = () => controller.signal.aborted || abortRef.current !== controller;

      try {
        await streamAssistantChat(
          {
            conversation_id: conversationIdRef.current,
            message: text,
            current_route: sanitizeRouteForApi(currentRoute),
          },
          {
            onMeta: (meta) => {
              if (isStale()) return;
              receivedAnyEvent = true;
              setConversationId(meta.conversation_id);
              setQuotaUsed(meta.daily_used);
              setQuotaLimit(meta.daily_limit);
            },
            onTool: (tool) => {
              if (isStale()) return;
              receivedAnyEvent = true;
              setActiveToolLabel(tool.label);
            },
            onDelta: (delta) => {
              if (isStale()) return;
              receivedAnyEvent = true;
              setActiveToolLabel(null);
              setMessages((prev) =>
                prev.map((m) =>
                  m.id === tempAssistantId ? { ...m, content: m.content + delta.text } : m,
                ),
              );
            },
            onCitations: (payload) => {
              if (isStale()) return;
              receivedAnyEvent = true;
              setMessages((prev) =>
                prev.map((m) =>
                  m.id === tempAssistantId ? { ...m, citations: payload.citations } : m,
                ),
              );
            },
            onDone: (done) => {
              if (isStale()) return;
              receivedAnyEvent = true;
              receivedDone = true;
              setActiveToolLabel(null);
              setConversationId(done.conversation_id);
              setMessages((prev) =>
                prev.map((m) =>
                  m.id === tempAssistantId
                    ? { ...m, id: done.message_id, tools_used: done.tools_used }
                    : m,
                ),
              );
              void queryClient.invalidateQueries({ queryKey: ["assistant-conversations"] });
              void queryClient.invalidateQueries({ queryKey: ["assistant-status"] });
            },
            onError: (errEv) => {
              if (isStale()) return;
              receivedAnyEvent = true;
              receivedError = true;
              setActiveToolLabel(null);
              setMessages((prev) => dropEmptyPlaceholder(prev, tempAssistantId));
              setErrorBanner(errEv.detail || "Trợ lý AI gặp lỗi khi xử lý yêu cầu.");
            },
          },
          controller.signal,
        );

        if (!isStale() && !receivedDone && !receivedError) {
          if (!receivedAnyEvent) {
            setMessages((prev) => prev.filter((m) => m.id !== tempUserId && m.id !== tempAssistantId));
            setDraft(overrideText ? text : previousDraft);
          } else {
            setMessages((prev) => dropEmptyPlaceholder(prev, tempAssistantId));
          }
          setErrorBanner("Kết nối Trợ lý AI bị gián đoạn trước khi hoàn tất. Vui lòng thử lại.");
        }
      } catch (err) {
        if (isStale()) return;
        if (!receivedAnyEvent) {
          setMessages((prev) => prev.filter((m) => m.id !== tempUserId && m.id !== tempAssistantId));
          setDraft(overrideText ? text : previousDraft);
        } else {
          setMessages((prev) => dropEmptyPlaceholder(prev, tempAssistantId));
        }
        if (err instanceof ApiError) {
          setErrorBanner(err.detail);
          if (err.status === 429) void queryClient.invalidateQueries({ queryKey: ["assistant-status"] });
        } else {
          setErrorBanner(err instanceof Error ? err.message : "Không thể gửi câu hỏi tới Trợ lý AI.");
        }
      } finally {
        if (abortRef.current === controller) {
          abortRef.current = null;
          activePlaceholderRef.current = null;
          setIsStreaming(false);
          setActiveToolLabel(null);
        }
      }
    },
    [currentRoute, draft, isStreaming, loadingMessages, queryClient],
  );

  return {
    conversationId,
    messages,
    draft,
    setDraft,
    isStreaming,
    activeToolLabel,
    errorBanner,
    loadingMessages,
    deletingId,
    quotaUsed,
    quotaLimit,
    stop,
    resetConversation,
    selectConversation,
    deleteConversation,
    sendMessage,
  };
}
