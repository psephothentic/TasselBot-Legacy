/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
import type { ComponentPropsWithoutRef } from "react";

/** A `#` link, such as a footnote's, moves within its reply: every reply numbers its footnotes from 1. */
export function InReplyAnchor({
  href,
  ...props
}: ComponentPropsWithoutRef<"a"> & { href: string }) {
  return (
    <a
      {...props}
      href={href}
      onClick={(event) => {
        event.preventDefault();
        const reply = event.currentTarget.closest(".rk-chat-markdown");
        const id = href.slice(1);
        const target = [...(reply?.querySelectorAll<HTMLElement>("[id]") ?? [])].find(
          (element) => element.id === id,
        );
        if (!target) return;
        // Focus follows, as the browser's own jump would move it, so Tab continues from the note.
        if (!target.matches("a[href], [tabindex]")) target.tabIndex = -1;
        target.focus({ preventScroll: true });
        target.scrollIntoView({ block: "nearest" });
      }}
    />
  );
}

