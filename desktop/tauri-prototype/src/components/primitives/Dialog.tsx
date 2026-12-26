import { useEffect, useId, useRef, useState } from "react";
import { X } from "lucide-react";
import type { ReactNode, PointerEvent as ReactPointerEvent, KeyboardEvent as ReactKeyboardEvent } from "react";
import { useExitPresence } from "../../hooks/useExitPresence";

const dialogExitDurationMs = 180;

export function Dialog({
  title,
  description,
  onClose,
  children,
  className = "",
}: {
  title: string;
  description?: string;
  onClose: () => void;
  children: (requestClose: () => void) => ReactNode;
  className?: string;
}) {
  const titleId = useId();
  const descriptionId = useId();
  const panelRef = useRef<HTMLDivElement>(null);
  const closeNotifiedRef = useRef(false);
  const [open, setOpen] = useState(true);
  const mounted = useExitPresence(open, dialogExitDurationMs);

  useEffect(() => {
    if (!mounted) return;
    const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const firstControl = panelRef.current?.querySelector<HTMLElement>(
      "[data-dialog-initial-focus], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled])",
    );
    (firstControl ?? panelRef.current)?.focus();
    return () => {
      previousFocus?.focus();
    };
  }, [mounted]);

  useEffect(() => {
    if (mounted || open || closeNotifiedRef.current) return;
    closeNotifiedRef.current = true;
    onClose();
  }, [mounted, onClose, open]);

  function requestClose() {
    if (!open) return;
    setOpen(false);
  }

  function onBackdropPointerDown(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.target === event.currentTarget) requestClose();
  }

  function onPanelKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      requestClose();
      return;
    }
    if (!open || event.key !== "Tab") return;

    const controls = Array.from(
      event.currentTarget.querySelectorAll<HTMLElement>(
        "button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])",
      ),
    ).filter((element) => !element.closest("[hidden]"));
    const first = controls[0];
    const last = controls.at(-1);
    if (!first || !last) {
      event.preventDefault();
      event.currentTarget.focus();
      return;
    }
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  if (!mounted) return null;

  return (
    <div
      className="dialog-overlay"
      data-state={open ? "open" : "closing"}
      aria-hidden={!open}
      onPointerDown={onBackdropPointerDown}
    >
      <div
        ref={panelRef}
        className={"dialog-panel " + className}
        data-state={open ? "open" : "closing"}
        role="dialog"
        aria-modal={open}
        aria-labelledby={titleId}
        aria-describedby={description ? descriptionId : undefined}
        aria-hidden={!open}
        inert={!open}
        tabIndex={-1}
        onKeyDown={onPanelKeyDown}
      >
        <header className="dialog-header">
          <div>
            <h2 id={titleId}>{title}</h2>
            {description ? <p id={descriptionId}>{description}</p> : null}
          </div>
          <button type="button" className="dialog-close-control" onClick={requestClose} aria-label="Close dialog" title="Close dialog"><X size={16} strokeWidth={1.7} aria-hidden="true" /></button>
        </header>
        {children(requestClose)}
      </div>
    </div>
  );
}
