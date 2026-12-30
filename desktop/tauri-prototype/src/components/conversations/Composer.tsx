import { ArrowUp, Square } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { MessageRecord } from "../../runtime/contracts";
import { Button, Textarea } from "../../vendor/rakazo/ui-web";

export function Composer({
  teammateName,
  conversationId,
  disabled,
  streamingMessage,
  onSend,
  onStop,
}: {
  teammateName: string;
  conversationId: string | null;
  disabled: boolean;
  streamingMessage: MessageRecord | null;
  onSend: (conversationId: string, text: string) => Promise<unknown>;
  onStop: (messageId: string) => Promise<unknown>;
}) {
  const [draft, setDraft] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const resizeAnimation = useRef<Animation | null>(null);
  const sendToken = useRef(0);
  const active = Boolean(streamingMessage);

  useEffect(() => {
    setDraft("");
    setError(null);
    setSubmitting(false);
    if (textareaRef.current) textareaRef.current.style.height = "auto";
  }, [conversationId]);

  useEffect(() => {
    const preference = window.matchMedia("(prefers-reduced-motion: reduce)");
    function onPreferenceChange(event: MediaQueryListEvent) {
      if (!event.matches) return;
      resizeAnimation.current?.cancel();
      resizeAnimation.current = null;
      const textarea = textareaRef.current;
      if (textarea) textarea.style.height = `${Math.min(textarea.scrollHeight, 180)}px`;
    }
    preference.addEventListener("change", onPreferenceChange);
    return () => preference.removeEventListener("change", onPreferenceChange);
  }, []);

  useLayoutEffect(() => {
    const textarea = textareaRef.current;
    if (!textarea) return;
    resizeAnimation.current?.cancel();
    resizeAnimation.current = null;
    const currentHeight = textarea.getBoundingClientRect().height;
    textarea.style.height = "auto";
    const targetHeight = Math.min(textarea.scrollHeight, 180);
    textarea.style.height = `${currentHeight}px`;
    if (Math.abs(targetHeight - currentHeight) < 1 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      textarea.style.height = `${targetHeight}px`;
      return;
    }
    const durationValue = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--motion-composer-resize")) || 180;
    const animation = textarea.animate(
      [{ height: `${currentHeight}px` }, { height: `${targetHeight}px` }],
      { duration: durationValue, easing: "cubic-bezier(0.16, 1, 0.3, 1)", fill: "both" },
    );
    resizeAnimation.current = animation;
    animation.onfinish = () => {
      if (resizeAnimation.current !== animation) return;
      textarea.style.height = `${targetHeight}px`;
      resizeAnimation.current = null;
      animation.cancel();
    };
    return () => {
      if (resizeAnimation.current === animation) {
        animation.cancel();
        resizeAnimation.current = null;
      }
    };
  }, [draft]);

  async function submit() {
    const text = draft.trim();
    if (!text || !conversationId || disabled || submitting || active) return;
    const token = ++sendToken.current;
    setSubmitting(true);
    setError(null);
    try {
      await onSend(conversationId, text);
      if (sendToken.current === token) setDraft("");
    } catch (cause) {
      if (sendToken.current === token) setError(cause instanceof Error ? cause.message : "The message could not be sent.");
    } finally {
      if (sendToken.current === token) setSubmitting(false);
    }
  }

  async function stop() {
    if (!streamingMessage) return;
    setError(null);
    try { await onStop(streamingMessage.id); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "The response could not be stopped."); }
  }

  return (
    <div className="composer-area">
      {error ? <p className="composer-error" role="alert">{error}</p> : null}
      <form className="composer" onSubmit={(event) => { event.preventDefault(); void submit(); }} aria-label="Conversation message composer">
        <label className="composer-field-label">
          <span className="visually-hidden">Message {teammateName}</span>
          <Textarea
            className="composer-input"
            ref={textareaRef}
            value={draft}
            onChange={(event) => setDraft(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "." && event.metaKey && active) {
                event.preventDefault();
                void stop();
                return;
              }
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                event.currentTarget.form?.requestSubmit();
              }
            }}
            rows={1}
            maxLength={12000}
            placeholder={disabled ? "Select a conversation to begin" : `Message ${teammateName}`}
            disabled={disabled}
          />
        </label>
        <div className="composer-action-slot" data-active={active}>
          {active ? <Button type="button" variant="ghost" size="sm" className="composer-stop-control" onClick={() => void stop()} aria-label="Stop generation" title="Stop generation"><Square size={13} fill="currentColor" aria-hidden="true" /><span>Stop</span></Button> : (
            <Button type="submit" variant="ghost" size="icon-lg" className="composer-send-control" disabled={!draft.trim() || disabled || submitting} aria-label="Send message" title="Send message">
              <ArrowUp size={19} strokeWidth={2.1} aria-hidden="true" />
            </Button>
          )}
        </div>
      </form>
      <div className="composer-hint"><span>Return to send</span><span>Shift + Return for a new line</span></div>
    </div>
  );
}
