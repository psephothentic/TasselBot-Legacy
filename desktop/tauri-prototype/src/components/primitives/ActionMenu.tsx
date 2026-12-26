import { ChevronDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent, ReactNode } from "react";
import { useExitPresence } from "../../hooks/useExitPresence";
import { IconButton } from "./IconButton";

export type MenuAction = { label: string; onSelect: () => void };

const menuExitDurationMs = 150;

export function ActionMenu({
  label,
  actions,
  children,
}: {
  label: string;
  actions: readonly MenuAction[];
  children?: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const mounted = useExitPresence(open, menuExitDurationMs);
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const itemsRef = useRef<Array<HTMLButtonElement | null>>([]);

  useEffect(() => {
    if (!open) return;
    itemsRef.current[0]?.focus();

    function onPointerDown(event: PointerEvent) {
      if (event.target instanceof Node && !rootRef.current?.contains(event.target)) {
        setOpen(false);
        if (rootRef.current?.contains(document.activeElement)) triggerRef.current?.focus();
      }
    }
    function onWindowKeyDown(event: globalThis.KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        setOpen(false);
        triggerRef.current?.focus();
      }
    }
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onWindowKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onWindowKeyDown);
    };
  }, [open]);

  function onMenuKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    if (event.key === "Tab") {
      event.preventDefault();
      const trigger = triggerRef.current;
      const candidates = Array.from(
        document.querySelectorAll<HTMLElement>(
          "button:not(:disabled), a[href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])",
        ),
      ).filter((item) => {
        if (item === trigger) return true;
        return (
          !rootRef.current?.contains(item) &&
          !item.closest("[inert], [hidden], [aria-hidden='true']")
        );
      });
      const currentIndex = trigger ? candidates.indexOf(trigger) : -1;
      const nextIndex = currentIndex + (event.shiftKey ? -1 : 1);
      setOpen(false);
      (candidates[nextIndex] ?? trigger)?.focus();
      return;
    }
    if (actions.length === 0) return;
    const activeIndex = itemsRef.current.findIndex((item) => item === document.activeElement);
    let nextIndex: number | null = null;
    if (event.key === "ArrowDown") nextIndex = (activeIndex + 1) % actions.length;
    if (event.key === "ArrowUp") nextIndex = (activeIndex - 1 + actions.length) % actions.length;
    if (event.key === "Home") nextIndex = 0;
    if (event.key === "End") nextIndex = actions.length - 1;
    if (nextIndex === null) return;
    event.preventDefault();
    itemsRef.current[nextIndex]?.focus();
  }

  return (
    <div className="action-menu" ref={rootRef}>
      <IconButton
        ref={triggerRef}
        label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            setOpen(true);
          }
        }}
      >
        {children ?? <ChevronDown size={15} strokeWidth={1.8} aria-hidden="true" />}
      </IconButton>
      {mounted ? (
        <div
          className="menu-panel"
          data-state={open ? "open" : "closing"}
          role="menu"
          aria-label={label}
          aria-hidden={!open}
          onKeyDown={onMenuKeyDown}
        >
          {actions.map((action, index) => (
            <button
              key={action.label}
              ref={(node) => {
                itemsRef.current[index] = node;
              }}
              type="button"
              role="menuitem"
              tabIndex={open ? 0 : -1}
              className="menu-item"
              onClick={() => {
                setOpen(false);
                triggerRef.current?.focus();
                action.onSelect();
              }}
            >
              {action.label}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}
