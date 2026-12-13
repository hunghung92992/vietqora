import { apiRequest } from "@/lib/api";
import type {
  ArchiveEntry,
  ChannelMapping,
  CreateAgentResponse,
  CreateChannelRequest,
  CreateMappingRequest,
  DryRunRequest,
  DryRunResponse,
  EdgeAgent,
  EdgeChannel,
  EdgeCommand,
  EdgeStats,
  QuarantineItem,
  RotateTokenResponse,
} from "./types";

export const lisBridgeApi = {
  listAgents: () => apiRequest<EdgeAgent[]>("/lis-bridge/agents"),
  createAgent: (device_name: string) =>
    apiRequest<CreateAgentResponse>("/lis-bridge/agents", { method: "POST", body: { device_name } }),
  rotateAgent: (id: string) =>
    apiRequest<RotateTokenResponse>(`/lis-bridge/agents/${id}/rotate`, { method: "POST" }),
  revokeAgent: (id: string) =>
    apiRequest<{ revoked: boolean }>(`/lis-bridge/agents/${id}`, { method: "DELETE" }),
  listChannels: () => apiRequest<EdgeChannel[]>("/lis-bridge/channels"),
  createChannel: (body: CreateChannelRequest) =>
    apiRequest<EdgeChannel>("/lis-bridge/channels", { method: "POST", body }),
  updateChannel: (id: string, body: Partial<CreateChannelRequest>) =>
    apiRequest<{ updated: boolean }>(`/lis-bridge/channels/${id}`, { method: "PATCH", body }),
  deleteChannel: (id: string) =>
    apiRequest<{ deleted: boolean }>(`/lis-bridge/channels/${id}`, { method: "DELETE" }),
  dryRun: (body: DryRunRequest) =>
    apiRequest<DryRunResponse>("/lis-bridge/channels/dry-run", { method: "POST", body }),
  listMappings: () => apiRequest<ChannelMapping[]>("/lis-bridge/mappings"),
  createMapping: (body: CreateMappingRequest) =>
    apiRequest<ChannelMapping>("/lis-bridge/mappings", { method: "POST", body }),
  updateMapping: (id: string, body: Record<string, unknown>) =>
    apiRequest<{ updated: boolean }>(`/lis-bridge/mappings/${id}`, { method: "PATCH", body }),
  deleteMapping: (id: string) =>
    apiRequest<{ deleted: boolean }>(`/lis-bridge/mappings/${id}`, { method: "DELETE" }),
  listQuarantine: () => apiRequest<QuarantineItem[]>("/lis-bridge/quarantine"),
  reprocessQuarantine: (id: string, chain_id: string) =>
    apiRequest<{ reprocessed: boolean }>(`/lis-bridge/quarantine/${id}/reprocess`, {
      method: "POST",
      body: { chain_id },
    }),
  dismissQuarantine: (id: string) =>
    apiRequest<{ dismissed: boolean }>(`/lis-bridge/quarantine/${id}/dismiss`, { method: "POST" }),
  listArchive: () => apiRequest<ArchiveEntry[]>("/lis-bridge/archive"),
  listCommands: () => apiRequest<EdgeCommand[]>("/lis-bridge/commands"),
  createCommand: (body: {
    agent_id: string;
    channel_id?: string;
    command_type: "REPLAY_ARCHIVE" | "TEST_PORT" | "RELOAD_CONFIG";
    payload: Record<string, unknown>;
  }) => apiRequest<EdgeCommand>("/lis-bridge/commands", { method: "POST", body }),
  stats: () => apiRequest<EdgeStats>("/lis-bridge/stats"),
};
