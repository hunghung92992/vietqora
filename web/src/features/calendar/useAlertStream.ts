import * as React from "react";
import { useQueryClient } from "@tanstack/react-query";

import { buildApiUrl, getInMemoryAccessToken, getSuperSessionId } from "@/lib/api";
import { canViewPage } from "@/lib/page-permissions";
import { useAuth } from "@/contexts/auth-context";

function isCalendarEvent(name: string): boolean {
  return name === "ALERT_UPDATED" || name === "HANDOVER_CREATED";
}

export function useAlertStream(): void {
  const { me, isLocked } = useAuth();
  const client = useQueryClient();
  const tenantId = me?.tenant.id ?? "";
  const userId = me?.user.id ?? "";
  const superSessionId = me?.super_context?.session_id ?? getSuperSessionId() ?? "";
  const enabled = Boolean(
    me &&
      tenantId &&
      !isLocked &&
      canViewPage(me, "calendar") &&
      me.tenant.enabled_modules.includes("MOD-015"),
  );

  React.useEffect(() => {
    if (!enabled) return;
    const controller = new AbortController();
    let reconnectTimer: number | null = null;
    let stopped = false;
    let attempt = 0;

    const invalidate = (eventName: string) => {
      if (eventName === "ALERT_UPDATED") {
        void client.invalidateQueries({ queryKey: ["mod015", "alerts"] });
      } else if (eventName === "HANDOVER_CREATED") {
        void client.invalidateQueries({ queryKey: ["mod015", "handovers"] });
      }
    };

    const parseFrame = (frame: string) => {
      let eventName = "message";
      for (const line of frame.split("\n")) {
        if (line.startsWith("event:")) eventName = line.slice(6).trim();
      }
      if (isCalendarEvent(eventName)) invalidate(eventName);
    };

    const connect = async (): Promise<void> => {
      if (stopped || controller.signal.aborted) return;
      const headers = new Headers({ Accept: "text/event-stream" });
      const token = getInMemoryAccessToken();
      if (token) headers.set("Authorization", `Bearer ${token}`);
      const superSid = getSuperSessionId();
      if (superSid) headers.set("X-Super-Session-Id", superSid);

      try {
        const response = await fetch(buildApiUrl("/events/stream"), {
          credentials: "include",
          headers,
          signal: controller.signal,
        });
        if (!response.ok || !response.body) throw new Error(`SSE HTTP ${response.status}`);
        attempt = 0;
        const reader = response.body.getReader();
        const decoder = new TextDecoder();
        let buffer = "";
        while (!controller.signal.aborted) {
          const { value, done } = await reader.read();
          if (done) break;
          buffer = (buffer + decoder.decode(value, { stream: true })).replace(/\r\n/g, "\n");
          let boundary = buffer.indexOf("\n\n");
          while (boundary >= 0) {
            parseFrame(buffer.slice(0, boundary));
            buffer = buffer.slice(boundary + 2);
            boundary = buffer.indexOf("\n\n");
          }
        }
      } catch (error) {
        if (
          !controller.signal.aborted &&
          !(error instanceof DOMException && error.name === "AbortError")
        ) {
          attempt = Math.min(attempt + 1, 3);
        }
      }
      if (!stopped && !controller.signal.aborted) {
        const delay = [3000, 10000, 30000][Math.min(attempt, 2)];
        reconnectTimer = window.setTimeout(() => void connect(), delay);
      }
    };

    void connect();
    return () => {
      stopped = true;
      controller.abort();
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer);
    };
  }, [client, enabled, tenantId, userId, superSessionId]);
}
