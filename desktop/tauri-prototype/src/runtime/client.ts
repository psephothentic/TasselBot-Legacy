import { invoke } from "@tauri-apps/api/core";
import type {
  ConversationCursor,
  ConversationPage,
  ConversationRecord,
  MessagePart,
  MessageRecord,
  ModelRoles,
  RuntimeResponse,
  TeammateProfile,
} from "./contracts";

type RuntimeResponseType = RuntimeResponse["type"];
type RuntimeResponseOf<T extends RuntimeResponseType> = Extract<RuntimeResponse, { type: T }>;

async function call<T extends RuntimeResponseType>(
  command: string,
  responseType: T,
  args?: Record<string, unknown>,
): Promise<RuntimeResponseOf<T>> {
  const response = await invoke<RuntimeResponse>(command, args);
  if (!response || response.type !== responseType) {
    throw new Error(`Runtime returned an unexpected response to ${command}.`);
  }
  return response as RuntimeResponseOf<T>;
}

export const runtimeApi = {
  async health() {
    return (await call("runtime_health", "health")).data;
  },
  async listTeammates(after?: string) {
    return (await call("list_teammates", "teammates", { after: after ?? null })).data.teammates;
  },
  async saveTeammate(teammateId: string | null, profile: TeammateProfile) {
    return (await call("save_teammate", "teammate", { teammate_id: teammateId, profile })).data.teammate;
  },
  async archiveTeammate(teammateId: string) {
    return (await call("archive_teammate", "teammate", { teammate_id: teammateId })).data.teammate;
  },
  async listConversations(teammateId: string, before?: ConversationCursor) {
    return (await call("list_conversations", "conversations", {
      teammate_id: teammateId,
      before: before ?? null,
    })).data.conversations;
  },
  async getConversation(conversationId: string) {
    return (await call("get_conversation", "conversation", { conversation_id: conversationId })).data.conversation;
  },
  async createConversation(teammateId: string, title: string) {
    return (await call("create_conversation", "conversation", { teammate_id: teammateId, title })).data.conversation;
  },
  async renameConversation(conversationId: string, title: string) {
    return (await call("rename_conversation", "conversation", { conversation_id: conversationId, title })).data.conversation;
  },
  async archiveConversation(conversationId: string) {
    return (await call("archive_conversation", "conversation", { conversation_id: conversationId })).data.conversation;
  },
  async readConversation(conversationId: string, beforePosition?: number): Promise<ConversationPage> {
    return (await call("read_conversation", "conversation_page", {
      conversation_id: conversationId,
      before_position: beforePosition ?? null,
    })).data;
  },
  async sendMessage(conversationId: string, messageId: string, parts: MessagePart[]): Promise<MessageRecord> {
    return (await call("send_message", "message", {
      conversation_id: conversationId,
      message_id: messageId,
      parts,
    })).data.message;
  },
  async repeatMessage(messageId: string, attemptId: string, mode: "retry" | "regenerate") {
    return (await call("repeat_message", "message", {
      message_id: messageId,
      attempt_id: attemptId,
      mode,
    })).data.message;
  },
  async stopMessage(messageId: string) {
    return (await call("stop_message", "message", { message_id: messageId })).data.message;
  },
  async watchMessage(messageId: string, afterRevision: number) {
    return (await call("watch_message", "message", {
      message_id: messageId,
      after_revision: afterRevision,
    })).data.message;
  },
  async listProviders() {
    return (await call("list_provider_inventory", "provider_inventory")).data.providers;
  },
  async listModelConnections() {
    return (await call("list_model_connections", "model_connections")).data;
  },
  async upsertModelConnection(connection: Record<string, unknown>, apiKey?: string) {
    return await call("upsert_model_connection", "model_connection_updated", {
      connection,
      api_key: apiKey ?? null,
    });
  },
  async disconnectModelConnection(connectionId: string) {
    return await call("disconnect_model_connection", "model_connection_disconnected", {
      connection_id: connectionId,
    });
  },
  async saveModelRouting(expected: ModelRoles, roles: ModelRoles) {
    return await call("compare_and_set_model_role_routing", "model_role_routing", { expected, roles });
  },
  async getModelRouting() {
    return (await call("get_model_role_routing", "model_role_routing")).data.roles;
  },
  async setTeammateModel(teammateId: string, target: ModelRoles["main"] | null) {
    return (await call("set_teammate_model", "model_role_routing", {
      teammate_id: teammateId,
      target,
    })).data.roles;
  },
  async updateCredential(connectionId: string, apiKey: string) {
    return await call("update_model_credential", "model_connection_updated", {
      connection_id: connectionId,
      api_key: apiKey,
    });
  },
  async discoverModels(connectionId: string) {
    return (await call("discover_models", "discovered_models", { connection_id: connectionId })).data.models;
  },
  async saveModelCard(connectionId: string, card: Record<string, unknown>) {
    return await call("save_model_card", "model_connection_updated", { connection_id: connectionId, card });
  },
  async listObjectives(limit = 50) {
    return (await call("list_objectives", "objectives", { limit })).data.objectives;
  },
  async listObjectiveLinks(objectiveIds: string[]) {
    return (await call("list_conversation_objective_links", "conversation_objective_links", {
      objective_ids: objectiveIds,
    })).data.links;
  },
  async getRun(runId: string) {
    return (await call("get_run", "run", { run_id: runId })).data.run;
  },
  async listEvents(runId: string, afterSequence: number, limit = 100) {
    return (await call("list_events", "events", {
      run_id: runId,
      after_sequence: afterSequence,
      limit,
    })).data;
  },
  async getRunActivity(runId: string) {
    return (await call("get_run_activity", "run_activity", { run_id: runId })).data;
  },
  async runCommand(command: "start_run" | "pause_run" | "resume_run" | "cancel_run" | "complete_run", runId: string) {
    return await call(command, "command_accepted", { run_id: runId });
  },
  async approve(approvalId: string, allow: boolean) {
    return await call("approve", "approval_decision", { approval_id: approvalId, allow });
  },
  async writeMarker(runId: string, marker: string) {
    return await call("execute_demo_action", "dispatch", {
      run_id: runId,
      step_id: "conversation-marker",
      call_id: "conversation-marker",
      message: marker,
    });
  },
  async createMarkerObjective(conversationId: string, request: string, marker: string) {
    return await call("create_conversation_objective", "objective_created", {
      conversation_id: conversationId,
      request,
      success_conditions: [`marker:${marker}`],
    });
  },
};

export type RuntimeConversation = ConversationRecord;
