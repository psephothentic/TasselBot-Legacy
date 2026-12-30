/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/* Modified for TasselBot: local Vite resolution and compatibility changes are documented in UPSTREAM.md. */
import { useEffect, useRef, useState } from "react";

type Watcher = { visible: boolean; notify: (visible: boolean, reduced: boolean) => void };
const watchers = new Map<Element, Watcher>();
let observer: IntersectionObserver | undefined;
let reducedMotion: MediaQueryList | undefined;

function notifyVisibility() {
  for (const watcher of watchers.values())
    watcher.notify(watcher.visible && !document.hidden, reducedMotion?.matches ?? false);
}

function watch(element: Element, notify: Watcher["notify"]) {
  if (watchers.size === 0) {
    reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
    reducedMotion.addEventListener("change", notifyVisibility);
    document.addEventListener("visibilitychange", notifyVisibility);
  }
  if (!observer && typeof IntersectionObserver !== "undefined") {
    observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        const watcher = watchers.get(entry.target);
        if (watcher && watcher.visible !== entry.isIntersecting) {
          watcher.visible = entry.isIntersecting;
          watcher.notify(watcher.visible && !document.hidden, reducedMotion?.matches ?? false);
        }
      }
    });
  }
  watchers.set(element, { visible: true, notify });
  notify(!document.hidden, reducedMotion?.matches ?? false);
  observer?.observe(element);
  return () => {
    observer?.unobserve(element);
    watchers.delete(element);
    if (watchers.size === 0) {
      observer?.disconnect();
      observer = undefined;
      document.removeEventListener("visibilitychange", notifyVisibility);
      reducedMotion?.removeEventListener("change", notifyVisibility);
      reducedMotion = undefined;
    }
  };
}

const paused = { visible: false, reduced: false };

/** One observer and one visibility listener serve every moving avatar on the page. */
export function useAvatarMotionVisibility<T extends Element = SVGSVGElement>(enabled: boolean) {
  const ref = useRef<T>(null);
  const [state, setState] = useState(enabled ? { visible: true, reduced: false } : paused);
  useEffect(() => {
    // Keep the first re-enabled commit still until watch reads current preferences.
    if (!enabled) {
      setState(paused);
      return;
    }
    if (ref.current)
      return watch(ref.current, (visible, reduced) =>
        setState((previous) =>
          previous.visible === visible && previous.reduced === reduced
            ? previous
            : { visible, reduced },
        ),
      );
  }, [enabled]);
  return { ref, visible: state.visible, reducedMotion: state.reduced };
}
