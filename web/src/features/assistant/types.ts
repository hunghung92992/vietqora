export interface AssistantStatus {
  enabled: boolean;
  daily_used: number;
  daily_limit: number;
  phase: string;
}

export interface AssistantCitation {
  source_type: string;
  label: string;
  reference?: string;
  queried_at?: string;
}

export interface ConversationSummary {
  id: string;
  title: string;
  last_route: string | null;
  created_at: string;
  updated_at: string;
}

export interface AssistantMessage {
  id: string;
  role: "USER" | "ASSISTANT";
  content: string;
  citations: AssistantCitation[];
  tools_used: string[];
  token_in: number | null;
  token_out: number | null;
  created_at: string;
}

export interface ChatRequestPayload {
  conversation_id?: string | null;
  message: string;
  current_route?: string | null;
}

export interface SseMetaEvent {
  conversation_id: string;
  daily_used: number;
  daily_limit: number;
}

export interface SseToolEvent {
  name: string;
  label: string;
}

export interface SseDeltaEvent {
  text: string;
}

export interface SseCitationsEvent {
  citations: AssistantCitation[];
}

export interface SseDoneEvent {
  conversation_id: string;
  message_id: string;
  tools_used: string[];
}

export interface SseErrorEvent {
  code: string;
  detail: string;
}

export interface StreamChatCallbacks {
  onMeta?: (payload: SseMetaEvent) => void;
  onTool?: (payload: SseToolEvent) => void;
  onDelta?: (payload: SseDeltaEvent) => void;
  onCitations?: (payload: SseCitationsEvent) => void;
  onDone?: (payload: SseDoneEvent) => void;
  onError?: (payload: SseErrorEvent) => void;
}
