import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ConversationRecord, MessageRecord, TeammateRecord } from "../../runtime/contracts";
import { isNearTranscriptEnd, restoredTranscriptScrollTop } from "../../state/scrollAnchoring";
import { Composer } from "./Composer";
import { MessageItem } from "./MessageItem";

function transcriptSummary(message: MessageRecord): string {
  return message.parts.map((part) => part.type === "text" ? part.text : "").join(" ").replace(/\s+/g, " ").trim();
}

export function ConversationCanvas({
  teammate,
  conversation,
  messages,
  hasOlder,
  loading,
  loadingOlder,
  error,
  streamingMessage,
  onSend,
  onStop,
  onRepeat,
  onLoadOlder,
}: {
  teammate: TeammateRecord;
  conversation: ConversationRecord | null;
  messages: readonly MessageRecord[];
  hasOlder: boolean;
  loading: boolean;
  loadingOlder: boolean;
  error: string | null;
  streamingMessage: MessageRecord | null;
  onSend: (conversationId: string, text: string) => Promise<unknown>;
  onStop: (messageId: string) => Promise<unknown>;
  onRepeat: (message: MessageRecord, mode: "retry" | "regenerate") => Promise<unknown>;
  onLoadOlder: () => Promise<void>;
}) {
  const transcriptRef = useRef<HTMLDivElement>(null);
  const scrollPositions = useRef(new Map<string, number>());
  const activeConversationId = useRef<string | null>(null);
  const previousMessages = useRef<readonly MessageRecord[]>([]);
  const previousLoading = useRef(false);
  const stickToBottom = useRef(true);
  const prependingHeight = useRef<number | null>(null);
  const [arrivalIds, setArrivalIds] = useState<ReadonlySet<string>>(() => new Set());
  const latestAssistantId = messages.at(-1)?.role === "assistant" ? messages.at(-1)?.id : undefined;
  const firstText = useMemo(() => messages.find((message) => transcriptSummary(message)) ?? null, [messages]);

  useLayoutEffect(() => {
    const element = transcriptRef.current;
    if (!element) return;
    if (activeConversationId.current !== conversation?.id) {
      activeConversationId.current = conversation?.id ?? null;
      prependingHeight.current = null;
      const saved = conversation ? scrollPositions.current.get(conversation.id) : undefined;
      element.scrollTop = restoredTranscriptScrollTop(saved, element.scrollHeight, element.clientHeight);
      stickToBottom.current = saved === undefined || isNearTranscriptEnd(element.scrollHeight, element.scrollTop, element.clientHeight);
      previousMessages.current = messages;
      previousLoading.current = loading;
      setArrivalIds(new Set());
      return;
    }

    const previous = previousMessages.current;
    const wasPrepending = prependingHeight.current !== null;
    const initialLoadFinished = previousLoading.current && !loading;
    if (initialLoadFinished) {
      previousMessages.current = messages;
      previousLoading.current = loading;
      return;
    }
    if (prependingHeight.current !== null) {
      if (messages.length > previous.length) element.scrollTop += element.scrollHeight - prependingHeight.current;
      prependingHeight.current = null;
    } else if (stickToBottom.current && (messages.length !== previous.length || messages.some((message, index) => message.id === previous[index]?.id && message.revision !== previous[index]?.revision))) {
      element.scrollTop = element.scrollHeight;
    }

    const oldIds = new Set(previous.map((message) => message.id));
    const added = wasPrepending ? [] : messages.filter((message) => !oldIds.has(message.id)).map((message) => message.id);
    if (added.length) {
      setArrivalIds(new Set(added));
      const timer = window.setTimeout(() => setArrivalIds(new Set()), 260);
      previousMessages.current = messages;
      previousLoading.current = loading;
      return () => window.clearTimeout(timer);
    }
    previousMessages.current = messages;
    previousLoading.current = loading;
  }, [conversation?.id, loading, messages]);

  useEffect(() => {
    const element = transcriptRef.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const content = element.querySelector<HTMLElement>(".message-stack");
    if (!content) return;
    const observer = new ResizeObserver(() => {
      if (stickToBottom.current) element.scrollTop = element.scrollHeight;
    });
    observer.observe(content);
    return () => observer.disconnect();
  }, [conversation?.id, messages.length]);

  function onTranscriptScroll(element: HTMLDivElement) {
    scrollPositions.current.set(conversation?.id ?? "", element.scrollTop);
    stickToBottom.current = isNearTranscriptEnd(element.scrollHeight, element.scrollTop, element.clientHeight);
    if (element.scrollTop <= 64 && hasOlder && !loadingOlder && prependingHeight.current === null) {
      prependingHeight.current = element.scrollHeight;
      void onLoadOlder().catch(() => { prependingHeight.current = null; });
    }
  }

  const firstMessage = messages[0];
  return (
    <section className="conversation-body">
      <div
        className="transcript"
        ref={transcriptRef}
        onScroll={(event) => onTranscriptScroll(event.currentTarget)}
        role="log"
        aria-label="Conversation messages"
        aria-live="off"
        aria-relevant="additions text"
      >
        {loadingOlder ? <div className="history-loading" role="status">Loading earlier messages…</div> : null}
        {messages.length > 0 ? (
          <>
            <div className="conversation-time-divider"><time dateTime={firstMessage?.created_at}>{firstText ? new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(new Date(firstText.created_at)) : "Conversation"}</time></div>
            <div className="message-stack">
              {messages.map((message) => (
                <MessageItem
                  key={message.id}
                  message={message}
                  teammate={teammate}
                  isLatestAssistant={message.id === latestAssistantId}
                  arrival={arrivalIds.has(message.id)}
                  onStop={(id) => { void onStop(id).catch(() => undefined); }}
                  onRepeat={(item, mode) => { void onRepeat(item, mode).catch(() => undefined); }}
                />
              ))}
            </div>
          </>
        ) : loading ? (
          <div className="conversation-empty"><div><h2>Loading conversation</h2><p>Reading durable message history from the local runtime.</p></div></div>
        ) : error ? (
          <div className="conversation-empty"><div><h2>Conversation unavailable</h2><p>{error}</p></div></div>
        ) : (
          <div className="conversation-empty"><div><h2>Start a conversation</h2><p>Messages and streamed replies are stored by the local TasselBot runtime.</p></div></div>
        )}
      </div>
      {error && messages.length > 0 ? <div className="conversation-inline-error" role="status">{error}</div> : null}
      <Composer
        key={conversation?.id ?? "no-conversation"}
        teammateName={teammate.profile.name}
        conversationId={conversation?.id ?? null}
        disabled={!conversation || conversation.archived || loading}
        streamingMessage={streamingMessage}
        onSend={onSend}
        onStop={onStop}
      />
    </section>
  );
}
