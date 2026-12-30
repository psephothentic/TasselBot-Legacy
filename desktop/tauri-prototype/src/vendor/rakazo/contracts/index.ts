/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/* TasselBot compatibility surface for the directly adopted Rakazo contracts. */
export * from "./bots/bot-avatar";
export * from "./text/markdown-text";
export * from "./text/link-label";
export * from "./text/trim-chars";

// ChatMarkdown only needs the text block shape here; TasselBot's durable protocol owns its
// actual message-part schema and is deliberately not replaced by the upstream contract.
export type MessageBlock = { kind: string; text: string; activity?: unknown };

export type RunStatus =
  | "queued"
  | "leased"
  | "running"
  | "waiting_input"
  | "waiting_takeover"
  | "completed"
  | "failed"
  | "cancelled";
export type RunTrigger = string;
export type ThreadMessage = {
  id: string;
  blocks: ReadonlyArray<{ kind: string; status?: string }>;
};

export function hasThinkingActivityMarker(payload: Record<string, unknown>): payload is {
  activity: { thinking: unknown };
} {
  const activity = payload.activity;
  return activity !== null && typeof activity === "object" && "thinking" in activity;
}
