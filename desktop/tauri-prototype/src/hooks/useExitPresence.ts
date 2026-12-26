import { useLayoutEffect, useState } from "react";

/** Retains an already-open panel for its exit transition; reduced motion exits immediately. */
export function useExitPresence(open: boolean, exitDurationMs: number): boolean {
  const [mounted, setMounted] = useState(open);

  useLayoutEffect(() => {
    if (open) {
      setMounted(true);
      return;
    }
    if (!mounted) return;

    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setMounted(false);
      return;
    }

    const timer = window.setTimeout(() => setMounted(false), exitDurationMs);
    return () => window.clearTimeout(timer);
  }, [exitDurationMs, mounted, open]);

  return mounted;
}
