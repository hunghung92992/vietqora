import {
  ApiError,
  apiRequest,
  buildApiUrl,
  dispatchAuthError,
  getInMemoryAccessToken,
  getSuperSessionId,
  type ProblemDetails,
} from "@/lib/api";
import type {
  AssistantMessage,
  AssistantStatus,
  ChatRequestPayload,
  ConversationSummary,
  SseCitationsEvent,
  SseDeltaEvent,
  SseDoneEvent,
  SseErrorEvent,
  SseMetaEvent,
  SseToolEvent,
  StreamChatCallbacks,
} from "./types";

export const assistantApi = {
  getStatus: () =>
    apiRequest<AssistantStatus>("/assistant/status", {
      method: "GET",
      suppressGlobalAuthEvents: true,
    }),

  listConversations: () =>
    apiRequest<ConversationSummary[]>("/assistant/conversations", {
      method: "GET",
    }),

  listMessages: (conversationId: string) =>
    apiRequest<AssistantMessage[]>(
      `/assistant/conversations/${encodeURIComponent(conversationId)}/messages`,
      { method: "GET" },
    ),

  deleteConversation: (conversationId: string) =>
    apiRequest<{ deleted: boolean; id: string }>(
      `/assistant/conversations/${encodeURIComponent(conversationId)}`,
      { method: "DELETE" },
    ),
};

function parseSseFrame(rawFrame: string, callbacks: StreamChatCallbacks): void {
  const lines = rawFrame.split("\n");
  let eventName = "message";
  const dataLines: string[] = [];

  for (const line of lines) {
    if (!line || line.startsWith(":")) continue;
    if (line.startsWith("event:")) {
      eventName = line.slice("event:".length).trim();
    } else if (line.startsWith("data:")) {
      dataLines.push(line.slice("data:".length).trimStart());
    }
  }

  if (dataLines.length === 0) return;
  const rawJson = dataLines.join("\n");
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    return;
  }
  if (typeof parsed !== "object" || parsed === null) return;

  switch (eventName) {
    case "meta":
      callbacks.onMeta?.(parsed as SseMetaEvent);
      break;
    case "tool":
      callbacks.onTool?.(parsed as SseToolEvent);
      break;
    case "delta":
      callbacks.onDelta?.(parsed as SseDeltaEvent);
      break;
    case "citations":
      callbacks.onCitations?.(parsed as SseCitationsEvent);
      break;
    case "done":
      callbacks.onDone?.(parsed as SseDoneEvent);
      break;
    case "error":
      callbacks.onError?.(parsed as SseErrorEvent);
      break;
    default:
      break;
  }
}

function mapAssistantFallbackCode(status: number): string {
  switch (status) {
    case 401:
      return "UNAUTHORIZED";
    case 403:
      return "FORBIDDEN";
    case 404:
      return "NOT_FOUND";
    case 422:
      return "VALIDATION_FAILED";
    case 423:
      return "SESSION_LOCKED";
    case 429:
      return "RATE_LIMITED";
    case 503:
      return "DATABASE_UNAVAILABLE";
    default:
      return "API_ERROR";
  }
}

async function parseErrorResponse(response: Response): Promise<ApiError> {
  const contentType = response.headers.get("content-type") ?? "";
  const isJson =
    contentType.includes("application/json") ||
    contentType.includes("application/problem+json");
  let body: unknown = null;
  try {
    body = isJson ? await response.json() : await response.text();
  } catch {
    body = null;
  }

  if (body && typeof body === "object" && "detail" in body) {
    const problem = body as Partial<ProblemDetails>;
    return new ApiError({
      status: problem.status ?? response.status,
      code: problem.code ?? mapAssistantFallbackCode(response.status),
      title: problem.title ?? response.statusText,
      detail: problem.detail ?? response.statusText,
      type: problem.type,
      trace_id: problem.trace_id,
      errors: problem.errors,
    });
  }

  const fallbackDetail =
    typeof body === "string" && body.trim().length > 0
      ? body.trim()
      : `Không thể kết nối Trợ lý AI (HTTP ${response.status}).`;

  return new ApiError({
    status: response.status,
    code: mapAssistantFallbackCode(response.status),
    title: response.statusText || "API_ERROR",
    detail: fallbackDetail,
  });
}

export async function streamAssistantChat(
  payload: ChatRequestPayload,
  callbacks: StreamChatCallbacks,
  signal?: AbortSignal,
): Promise<void> {
  const headers = new Headers();
  headers.set("Content-Type", "application/json");
  headers.set("Accept", "text/event-stream, application/problem+json, application/json");

  const token = getInMemoryAccessToken();
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }
  const superSid = getSuperSessionId();
  if (superSid) {
    headers.set("X-Super-Session-Id", superSid);
  }

  const url = buildApiUrl("/assistant/chat", false);

  let response: Response;
  try {
    response = await fetch(url, {
      method: "POST",
      credentials: "include",
      headers,
      body: JSON.stringify(payload),
      signal,
    });
  } catch (err) {
    if (signal?.aborted || (err instanceof Error && err.name === "AbortError")) {
      return;
    }
    throw new ApiError({
      status: 0,
      code: "NETWORK_ERROR",
      title: "NETWORK_ERROR",
      detail:
        err instanceof Error
          ? `Không thể kết nối máy chủ Trợ lý AI (${err.message}).`
          : "Không thể kết nối máy chủ Trợ lý AI.",
    });
  }

  if (!response.ok) {
    const apiError = await parseErrorResponse(response);
    dispatchAuthError(apiError);
    throw apiError;
  }

  const ct = (response.headers.get("content-type") ?? "").toLowerCase();
  if (!ct.includes("text/event-stream")) {
    throw new ApiError({
      status: 502,
      code: "INTERNAL",
      title: "INVALID_STREAM_CONTENT_TYPE",
      detail: "Máy chủ trả về định dạng không phải luồng sự kiện Trợ lý AI.",
    });
  }

  const reader = response.body?.getReader();
  if (!reader) {
    throw new ApiError({
      status: 500,
      code: "INTERNAL",
      title: "EMPTY_STREAM",
      detail: "Máy chủ không trả về luồng phản hồi từ Trợ lý AI.",
    });
  }

  const decoder = new TextDecoder("utf-8");
  let buffer = "";

  try {
    while (true) {
      if (signal?.aborted) return;
      const { value, done } = await reader.read();
      if (done) break;
      buffer = (buffer + decoder.decode(value, { stream: true })).replace(/\r\n/g, "\n");

      let sepIndex = buffer.indexOf("\n\n");
      while (sepIndex !== -1) {
        if (signal?.aborted) return;
        const frame = buffer.slice(0, sepIndex);
        buffer = buffer.slice(sepIndex + 2);
        parseSseFrame(frame, callbacks);
        sepIndex = buffer.indexOf("\n\n");
      }
    }

    if (signal?.aborted) return;
    buffer = (buffer + decoder.decode()).replace(/\r\n/g, "\n");
    if (buffer.trim().length > 0) {
      for (const frame of buffer.split("\n\n")) {
        if (signal?.aborted) return;
        if (frame.trim().length > 0) parseSseFrame(frame, callbacks);
      }
    }
  } catch (err) {
    if (signal?.aborted || (err instanceof Error && err.name === "AbortError")) {
      return;
    }
    throw err;
  } finally {
    try {
      reader.releaseLock();
    } catch {
      // Ignore releaseLock errors if stream already closed
    }
  }
}
