import { useCallback, useEffect, useState } from "react";

type MotionWatcher = {
  visible: boolean;
  notify: (visible: boolean, reducedMotion: boolean) => void;
};

const watchers = new Map<Element, MotionWatcher>();
let observer: IntersectionObserver | undefined;
let reducedMotion: MediaQueryList | undefined;

function notifyWatchers() {
  const reduced = reducedMotion?.matches ?? false;
  for (const watcher of watchers.values()) {
    watcher.notify(watcher.visible && !document.hidden, reduced);
  }
}

function watch(element: Element, notify: MotionWatcher["notify"]) {
  if (watchers.size === 0) {
    reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
    reducedMotion.addEventListener("change", notifyWatchers);
    document.addEventListener("visibilitychange", notifyWatchers);
  }

  if (!observer && typeof IntersectionObserver !== "undefined") {
    observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        const watcher = watchers.get(entry.target);
        if (watcher && watcher.visible !== entry.isIntersecting) {
          watcher.visible = entry.isIntersecting;
          watcher.notify(entry.isIntersecting && !document.hidden, reducedMotion?.matches ?? false);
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
      document.removeEventListener("visibilitychange", notifyWatchers);
      reducedMotion?.removeEventListener("change", notifyWatchers);
      reducedMotion = undefined;
    }
  };
}

/** One intersection observer and one document listener serve every avatar. */
export function useMotionVisibility(enabled = true) {
  const [element, setElement] = useState<SVGSVGElement | null>(null);
  const ref = useCallback((node: SVGSVGElement | null) => {
    setElement((current) => current === node ? current : node);
  }, []);
  const [state, setState] = useState({ visible: true, reducedMotion: false });

  useEffect(() => {
    if (!enabled) {
      setState((previous) => previous.visible || !previous.reducedMotion
        ? { visible: false, reducedMotion: previous.reducedMotion }
        : previous);
      return;
    }
    if (!element) return;

    return watch(element, (visible, reduced) => {
      setState((previous) => previous.visible === visible && previous.reducedMotion === reduced
        ? previous
        : { visible, reducedMotion: reduced });
    });
  }, [element, enabled]);

  return {
    ref,
    motionActive: enabled && state.visible && !state.reducedMotion,
  };
}
