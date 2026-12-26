export type TeammateProfile = {
  name: string;
  description: string;
  avatar: string;
  role: string;
  instructions: string;
  marker_enabled: boolean;
};

export type AvatarShape = "orb" | "drop" | "cloud" | "twin" | "capsule" | "triangle" | "square";
export type AvatarTone = "earth" | "red" | "orange-red" | "green" | "teal" | "blue" | "purple" | "magenta";
export type AvatarPresentation = { shape: AvatarShape; color: string; tone: AvatarTone };

export type TeammateRecord = {
  id: string;
  profile: TeammateProfile;
  archived: boolean;
  generating: boolean;
  active_objectives: number;
};

export type ConversationCursor = { id: string; updated_at: string };

export type ConversationRecord = {
  id: string;
  teammate_id: string;
  title: string;
  archived: boolean;
  updated_at: string;
};

export type MessagePart = { type: "text"; text: string };
export type MessageStatus = "streaming" | "completed" | "failed" | "cancelled" | "interrupted";
export type MessageRole = "user" | "assistant";

export type MessageAttribution = {
  connection_id: string;
  model_id: string;
  provider_request_id: string | null;
  finish_reason: string;
  input_tokens: number | null;
  output_tokens: number | null;
  total_tokens: number | null;
};

export type MessageRecord = {
  id: string;
  conversation_id: string;
  position: number;
  role: MessageRole;
  parts: MessagePart[];
  status: MessageStatus;
  input_id: string | null;
  replaces_id: string | null;
  revision: number;
  attribution: MessageAttribution | null;
  error: string | null;
  created_at: string;
};

export type ConversationPage = {
  runtime_instance_id: string;
  conversation: ConversationRecord;
  messages: MessageRecord[];
  has_older: boolean;
};

export type ModelTarget = {
  connection: string;
  model: string;
  reasoning_effort?: string;
};

export type ModelRoles = {
  main?: ModelTarget | null;
  main_fallbacks?: ModelTarget[];
  approval?: ModelTarget | null;
  approval_fallbacks?: ModelTarget[];
  image?: ModelTarget | null;
  video?: ModelTarget | null;
  agent_overrides?: Record<string, ModelTarget>;
};

export type ModelConnection = {
  id: string;
  provider: string | null;
  display_name: string;
  status: string;
  free_only: boolean;
  model_ids: string[];
};

export type ProviderRecord = {
  id: string;
  display_name: string;
  default_protocol: string;
  default_base_url: string | null;
  supported_protocols: string[];
  routing_fields: string[];
  auth_methods: string[];
  supports_discovery: boolean;
  supports_images: boolean;
  supports_video: boolean;
  supports_free_only: boolean;
  status: string;
  status_note: string;
};

export type RuntimeHealth = {
  runtime_version: string;
  protocol_version: number;
  database_schema_version: number;
  runtime_instance_id: string;
};

export type ObjectiveRecord = {
  id: string;
  owner_id: string;
  agent_id: string;
  request: string;
  success_conditions: string[];
  status: "active" | "completed" | "failed" | "cancelled";
  current_run_id: string;
  created_at: string;
  updated_at: string;
};

export type RunRecord = {
  id: string;
  objective_id: string;
  parent_run_id: string | null;
  status: string;
  created_at: string;
  updated_at: string;
  checkpoint_id: string | null;
  worker_id: string | null;
  fencing_token: number;
  background_authorized: boolean;
  paused_from: string | null;
  outcome: string | null;
  error: string | null;
};

export type RunEvent = {
  sequence: number;
  run_id: string;
  event_type: string;
  occurred_at: string;
  payload: Record<string, unknown>;
  worker_id: string | null;
  fencing_token: number | null;
};

export type ConversationObjectiveLink = { objective_id: string; conversation_id: string };

export type RuntimeResponse =
  | { type: "health"; data: RuntimeHealth }
  | { type: "teammates"; data: { teammates: TeammateRecord[] } }
  | { type: "teammate"; data: { teammate: TeammateRecord } }
  | { type: "conversations"; data: { conversations: ConversationRecord[] } }
  | { type: "conversation"; data: { conversation: ConversationRecord } }
  | { type: "conversation_page"; data: ConversationPage }
  | { type: "message"; data: { message: MessageRecord } }
  | { type: "provider_inventory"; data: { providers: ProviderRecord[] } }
  | { type: "model_connections"; data: { connections: ModelConnection[]; roles: ModelRoles } }
  | { type: "model_connection_updated"; data: { connection_id: string; reloaded: boolean } }
  | { type: "model_connection_disconnected"; data: { connection_id: string } }
  | { type: "model_role_routing"; data: { roles: ModelRoles } }
  | { type: "discovered_models"; data: { models: DiscoveredModel[] } }
  | { type: "objectives"; data: { objectives: ObjectiveRecord[] } }
  | { type: "conversation_objective_links"; data: { links: ConversationObjectiveLink[] } }
  | { type: "run"; data: { run: RunRecord | null } }
  | { type: "events"; data: { events: RunEvent[]; next_sequence: number } }
  | { type: "run_activity"; data: { approvals: ApprovalRecord[]; artifacts: ArtifactRecord[] } }
  | { type: "command_accepted"; data: { run: RunRecord } }
  | { type: "approval_decision"; data: { approval_id: string; status: string } }
  | { type: "dispatch"; data: { intent: Record<string, unknown>; result: Record<string, unknown> | null } }
  | { type: "objective_created"; data: { objective: ObjectiveRecord; run: RunRecord } };

export type DiscoveredModel = {
  id: string;
  context_tokens: number | null;
  max_output_tokens: number | null;
  free: boolean;
  supported_parameters: string[];
};

export type ApprovalRecord = {
  id: string;
  target_resource: string;
  status: string;
};

export type ArtifactRecord = { id: string; path: string | null };

export function teammateActivity(teammate: TeammateRecord, streamingText = ""): "idle" | "thinking" | "working" | "speaking" | "offline" {
  if (teammate.archived) return "offline";
  if (teammate.generating) return streamingText ? "speaking" : "thinking";
  if (teammate.active_objectives > 0) return "working";
  return "idle";
}

export const avatarChoices: readonly { id: string; label: string; shape: AvatarShape; color: string; tone: AvatarTone }[] = [
  { id: "person.crop.circle", label: "Person", shape: "orb", color: "#895CF5", tone: "purple" },
  { id: "sparkle", label: "Spark", shape: "twin", color: "#EB4799", tone: "magenta" },
  { id: "leaf", label: "Leaf", shape: "drop", color: "#5BC67A", tone: "green" },
  { id: "book", label: "Book", shape: "capsule", color: "#8D6541", tone: "earth" },
  { id: "terminal", label: "Terminal", shape: "square", color: "#3B82F6", tone: "blue" },
  { id: "compass.drawing", label: "Compass", shape: "triangle", color: "#EC712D", tone: "orange-red" },
  { id: "lightbulb", label: "Idea", shape: "cloud", color: "#55B9A7", tone: "teal" },
  { id: "heart.fill", label: "Heart", shape: "orb", color: "#EA4245", tone: "red" },
];

const avatarColors: ReadonlyArray<{ value: string; tone: AvatarTone }> = [
  { value: "#895CF5", tone: "purple" }, { value: "#3B82F6", tone: "blue" },
  { value: "#55B9A7", tone: "teal" }, { value: "#5BC67A", tone: "green" },
  { value: "#EA4245", tone: "red" }, { value: "#EC712D", tone: "orange-red" },
  { value: "#8D6541", tone: "earth" }, { value: "#EB4799", tone: "magenta" },
];

export function avatarString(shape: AvatarShape, color: string): string {
  const normalizedColor = color.toUpperCase();
  return avatarChoices.find((item) => item.shape === shape && item.color === normalizedColor)?.id
    ?? avatarChoices.find((item) => item.shape === shape)?.id
    ?? avatarChoices[0]!.id;
}

export function avatarPresentation(value: string): AvatarPresentation {
  const choice = avatarChoices.find((item) => item.id === value) ?? avatarChoices[0]!;
  const tone = avatarColors.find((item) => item.value === choice.color)?.tone ?? choice.tone;
  return { shape: choice.shape, color: choice.color, tone };
}
