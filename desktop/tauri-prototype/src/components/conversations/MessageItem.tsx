import { memo, useState } from "react";
import { Copy, RotateCcw, RotateCw, Square } from "lucide-react";
import type { MessageRecord, TeammateRecord } from "../../runtime/contracts";
import { MarkdownContent } from "./MarkdownContent";

function messageText(message: MessageRecord): string {
  return message.parts.map((part) => part.type === "text" ? part.text : "").join("\n");
}

function displayTime(value: string): string {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(date);
}

export const MessageItem = memo(function MessageItem({
  message,
  teammate,
  isLatestAssistant,
  arrival,
  onStop,
  onRepeat,
}: {
  message: MessageRecord;
  teammate: TeammateRecord;
  isLatestAssistant: boolean;
  arrival?: boolean;
  onStop: (messageId: string) => void;
  onRepeat: (message: MessageRecord, mode: "retry" | "regenerate") => void;
}) {
  const [copied, setCopied] = useState(false);
  const isUser = message.role === "user";
  const text = messageText(message);
  const canRetry = isLatestAssistant && ["failed", "cancelled", "interrupted"].includes(message.status);
  const canRegenerate = isLatestAssistant && message.status === "completed";

  async function copyMessage() {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1200);
    } catch {
      setCopied(false);
    }
  }

  return (
    <article
      className={`message-row ${isUser ? "message-from-user" : "message-from-teammate"}`}
      aria-label={`${isUser ? "You" : teammate.profile.name}, ${displayTime(message.created_at)}${message.status === "streaming" ? ", generating" : `, ${message.status}`}`}
      data-message-id={message.id}
      data-arrival={arrival ? "true" : undefined}
    >
      <div className="message-content-wrap">
        <div className={`message-bubble ${isUser ? "user-bubble" : "assistant-bubble"} ${message.status === "streaming" ? "message-streaming" : ""}`}>
          {text ? message.status === "streaming" ? <p className="streaming-text">{text}</p> : <MarkdownContent source={text} /> : null}
          {message.status === "streaming" && text ? <span className="streaming-caret" aria-hidden="true" /> : null}
          {message.status === "streaming" && !text ? <span className="typing-indicator" aria-label={`${teammate.profile.name} is responding`} role="status"><i /><i /><i /></span> : null}
          {message.status === "failed" || message.status === "interrupted" || message.status === "cancelled" ? (
            <p className="message-error" role="status">{message.error || (message.status === "cancelled" ? "Generation stopped." : "The response was interrupted.")}</p>
          ) : null}
        </div>
        <div className="message-meta-row">
          <time dateTime={message.created_at}>{displayTime(message.created_at)}</time>
          {message.status === "streaming" ? <span className="message-status">Responding</span> : null}
          {message.attribution ? <span title={`${message.attribution.connection_id} · ${message.attribution.model_id}`}>{message.attribution.model_id}</span> : null}
          {message.replaces_id ? <span>Regenerated</span> : null}
        </div>
        <div className="message-actions" aria-label="Message actions">
          {text ? <button type="button" title="Copy message" aria-label={copied ? "Copied message" : "Copy message"} onClick={() => void copyMessage()}><Copy size={14} aria-hidden="true" /><span>{copied ? "Copied" : "Copy"}</span></button> : null}
          {message.status === "streaming" && !isUser ? <button type="button" title="Stop response" aria-label="Stop response" onClick={() => onStop(message.id)}><Square size={13} fill="currentColor" aria-hidden="true" /><span>Stop</span></button> : null}
          {canRetry ? <button type="button" title="Retry response" aria-label="Retry response" onClick={() => onRepeat(message, "retry")}><RotateCcw size={14} aria-hidden="true" /><span>Retry</span></button> : null}
          {canRegenerate ? <button type="button" title="Regenerate response" aria-label="Regenerate response" onClick={() => onRepeat(message, "regenerate")}><RotateCw size={14} aria-hidden="true" /><span>Regenerate</span></button> : null}
        </div>
      </div>
    </article>
  );
});
