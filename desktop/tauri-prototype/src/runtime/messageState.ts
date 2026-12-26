import type { MessageRecord } from "./contracts";

export function orderMessages(messages: MessageRecord[]): MessageRecord[] {
  return messages.sort((left, right) => left.position - right.position || left.id.localeCompare(right.id));
}

/** Keep the newest persisted revision for each message, including explicit retry lineage. */
export function mergeMessagesByRevision(current: MessageRecord[], incoming: MessageRecord[]): MessageRecord[] {
  const byId = new Map(current.map((message) => [message.id, message]));
  for (const message of incoming) {
    const previous = byId.get(message.id);
    if (!previous || message.revision >= previous.revision) byId.set(message.id, message);
  }
  return orderMessages([...byId.values()]);
}

/** Replace the authoritative newest page; keep previously loaded older pages only on the same runtime. */
export function reconcileConversationPage(
  current: MessageRecord[],
  incoming: MessageRecord[],
  hasOlder: boolean,
  runtimeChanged: boolean,
  pagination = false,
): MessageRecord[] {
  if (runtimeChanged) return orderMessages([...incoming]);
  if (pagination) return mergeMessagesByRevision(current, incoming);
  const firstIncomingPosition = incoming[0]?.position;
  const older = !runtimeChanged && hasOlder && firstIncomingPosition !== undefined
    ? current.filter((message) => message.position < firstIncomingPosition)
    : [];
  return mergeMessagesByRevision(older, incoming);
}

/** An async response may update state only if it still belongs to the selected request. */
export function isCurrentSelection(
  requestedEpoch: number,
  currentEpoch: number,
  requestedConversationId: string,
  selectedConversationId: string | null,
): boolean {
  return requestedEpoch === currentEpoch && requestedConversationId === selectedConversationId;
}
