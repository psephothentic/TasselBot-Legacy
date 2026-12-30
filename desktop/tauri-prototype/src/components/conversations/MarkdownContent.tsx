import { lazy, Suspense } from "react";

const ChatMarkdown = lazy(async () => {
  const module = await import("../../vendor/rakazo/chat-ui/markdown.web");
  return { default: module.ChatMarkdown };
});

export function MarkdownContent({ source, streaming = false }: { source: string; streaming?: boolean }) {
  return (
    <Suspense fallback={<div className="message-markdown-loading" aria-busy="true">{source}</div>}>
      <ChatMarkdown streaming={streaming}>{source}</ChatMarkdown>
    </Suspense>
  );
}
